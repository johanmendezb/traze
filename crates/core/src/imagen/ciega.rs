//! Detección ciega: geometría una sola vez por ventana, y luego cada contenido candidato (DEC-028).

use super::{Hallazgo, Prueba};
use crate::{
    acusar::Codigo,
    afin::Afin,
    carga::VersionAlgoritmo,
    ciego::{self, Blanqueada, Candidata, Estimador, Lienzo, Parametros, Suma},
    color, ecc,
    espectro::Ensanchado,
    mascara::Perfil,
    plantilla::{Plantilla, TESELA},
    proyectiva::Proyectiva,
    Deteccion, IdContenido, LlaveCliente, PlanoY,
};

const VENTANAS: usize = 5;
/// Copia entera, a la mitad, a un cuarto y a un octavo.
const OCTAVAS: usize = 4;
/// Las dos últimas solo hacen falta si la copia es más grande que la huella (celdas de varios píxeles), y
/// se miran en la ventana central.
const OCTAVAS_CON_CUADRANTES: usize = 2;
const LADO_MINIMO_REDUCIDO: usize = 96;
/// Geometrías que se extienden a toda la copia si ninguna ventana basta.
const CRECIDAS: usize = 2;
/// Posiciones del mosaico que la plantilla no distingue: se repite 4x4 veces dentro de él.
pub(crate) const FASES: usize = 16;

/// Ventanas que se miran como mucho, contando las de cada octava.
const SITIOS: usize = VENTANAS * OCTAVAS_CON_CUADRANTES + OCTAVAS - OCTAVAS_CON_CUADRANTES;

/// Geometrías que prueba como mucho una detección ciega con cada llave, contenido y versión. El umbral
/// se corrige siempre por este máximo.
pub const GEOMETRIAS_CIEGAS: usize = (SITIOS * ciego::FINALISTAS + CRECIDAS) * FASES;

/// Contenidos cuyas tablas se tienen en memoria a la vez.
pub(crate) const TANDA: usize = 128;

/// Contenidos candidatos que admite una detección.
pub const CONTENIDOS_MAXIMOS: usize = 10_000;

/// Umbral del modo ciego con `llaves` llaves y `contenidos` candidatos.
pub fn umbral_ciego(llaves: usize, contenidos: usize) -> f64 {
    ecc::umbral(hipotesis(llaves, contenidos))
}

fn hipotesis(llaves: usize, contenidos: usize) -> usize {
    (GEOMETRIAS_CIEGAS * VersionAlgoritmo::CIEGAS_CONTADAS)
        .saturating_mul(llaves)
        .saturating_mul(contenidos)
}

/// Una ventana de la copia ya blanqueada, con la transformación de copia a ventana.
struct Ventana {
    b: Blanqueada,
    a_copia: Afin,
    primera_octava: bool,
}

/// Esquinas de las ventanas: la central y, si la copia es bastante mayor, una por cuadrante.
pub(crate) fn esquinas(p: &PlanoY, lado: usize) -> Vec<(usize, usize, usize, usize)> {
    let (w, h) = (p.ancho.min(lado), p.alto.min(lado));
    let (lx, ly) = (p.ancho - w, p.alto - h);
    let mut v = vec![(lx / 2, ly / 2, w, h)];
    if lx.max(ly) >= lado / 4 {
        for (i, j) in [(1, 1), (3, 3), (3, 1), (1, 3)] {
            let e = (lx * i / 4, ly * j / 4, w, h);
            if !v.contains(&e) {
                v.push(e);
            }
        }
    }
    v
}

/// Recorre las ventanas de una copia, blanqueándolas a medida que hacen falta.
pub(super) struct Ventanas {
    planos: [PlanoY; OCTAVAS],
    /// (octava, esquina y lados).
    sitios: Vec<(usize, (usize, usize, usize, usize))>,
}

impl Ventanas {
    pub(super) fn nuevas(copia: PlanoY) -> Self {
        let lado = Parametros::default().ventana;
        let mitad = ciego::reducir(&copia);
        let cuarto = ciego::reducir(&mitad);
        let octavo = ciego::reducir(&cuarto);
        let planos = [copia, mitad, cuarto, octavo];
        let mut sitios = Vec::new();
        for k in 0..VENTANAS {
            for o in 0..OCTAVAS {
                let p: &PlanoY = &planos[o];
                let (minimo, hasta) = if o < OCTAVAS_CON_CUADRANTES {
                    (ciego::LADO_MINIMO, VENTANAS)
                } else {
                    (LADO_MINIMO_REDUCIDO, 1)
                };
                if k < hasta && p.ancho.min(p.alto) >= minimo {
                    sitios.extend(esquinas(p, lado).get(k).map(|e| (o, *e)));
                }
            }
        }
        Self { planos, sitios }
    }

    fn ventana(&self, i: usize) -> Ventana {
        let (o, (x0, y0, w, h)) = self.sitios[i];
        Ventana {
            b: ciego::blanquear(&self.planos[o].recorte(x0, y0, w, h)),
            a_copia: a_copia(o, x0, y0),
            primera_octava: o == 0,
        }
    }
}

/// De una ventana de la octava `o` a la copia. El píxel i de la mitad es el centro de los píxeles 2i y
/// 2i + 1 de la copia.
pub(crate) fn a_copia(o: usize, x0: usize, y0: usize) -> Afin {
    let e = (1usize << o) as f64;
    Afin {
        m: [e, 0.0, 0.0, e],
        t: [
            e * x0 as f64 + 0.5 * (e - 1.0),
            e * y0 as f64 + 0.5 * (e - 1.0),
        ],
    }
}

/// Una geometría ya aplicada: los coeficientes de la ventana sumados por ranura del mosaico.
struct Leida {
    suma: Suma,
    /// Del original, módulo la tesela, a la copia.
    geo: Proyectiva,
    /// Centro de la ventana, en la copia.
    foco: (f64, f64),
}

/// Tablas de un contenido con una versión del formato.
struct Tabla<'a> {
    version: VersionAlgoritmo,
    contenido: &'a IdContenido,
    ens: Ensanchado,
    codigo: Codigo,
}

/// Lo que cambia con la llave: la plantilla de cada grupo de versiones que la comparten.
pub(super) struct Lector<'a> {
    est: Vec<Estimador>,
    llave: &'a LlaveCliente,
}

impl<'a> Lector<'a> {
    pub(super) fn nuevo(llave: &'a LlaveCliente) -> Self {
        let est = |g: &&[VersionAlgoritmo]| {
            Estimador::nuevo(&Plantilla::de_llave(llave, g[0]), Parametros::para(g[0]))
        };
        Self {
            est: VersionAlgoritmo::CIEGAS.iter().map(est).collect(),
            llave,
        }
    }

    fn tablas<'b>(
        &self,
        version: VersionAlgoritmo,
        contenidos: &'b [IdContenido],
    ) -> Vec<Tabla<'b>> {
        contenidos
            .iter()
            .map(|contenido| Tabla {
                version,
                contenido,
                ens: Ensanchado::de_llave(version, self.llave, contenido),
                codigo: Codigo::de_llave(self.llave, contenido),
            })
            .collect()
    }

    fn leer(v: &Ventana, a: &Proyectiva, p: &Perfil) -> Option<Leida> {
        Some(Leida {
            suma: ciego::acumular(&v.b, a, p)?,
            geo: Proyectiva::from(v.a_copia).tras(a),
            foco: v.a_copia.aplicar(
                (v.b.plano.ancho - 1) as f64 / 2.0,
                (v.b.plano.alto - 1) as f64 / 2.0,
            ),
        })
    }

    /// Prueba una geometría con todas las tablas y posiciones del mosaico.
    fn probar(&self, g: &Leida, tablas: &[Tabla], mejor: &mut Option<Hallazgo>) {
        for t in tablas {
            for k in 0..FASES {
                let (px, py) = (k % 4, k / 4);
                let suaves = g.suma.suaves(&t.ens, px, py);
                let Some(p) = t.codigo.puntajes(&suaves) else {
                    continue;
                };
                Hallazgo::proponer(mejor, p, || Prueba {
                    version: t.version,
                    llave: self.llave.clone(),
                    contenido: *t.contenido,
                    geometria: None,
                    geo: g.geo.tras(&corrida(px, py)),
                    foco: Some(g.foco),
                    suaves,
                });
            }
        }
    }

    /// Busca con cada grupo de versiones. Una versión anterior solo se prueba si la actual no acusa: casi
    /// nunca hay que preparar sus tablas.
    pub(super) fn buscar(
        &self,
        v: &Ventanas,
        contenidos: &[IdContenido],
        umbral: f64,
        mejor: &mut Option<Hallazgo>,
    ) -> bool {
        (VersionAlgoritmo::CIEGAS.iter().zip(&self.est))
            .any(|(g, est)| self.buscar_grupo(g, est, v, contenidos, umbral, mejor))
    }

    /// Recorre las ventanas hasta que alguna palabra llegue al umbral. Cada ventana se analiza una sola
    /// vez aunque los contenidos vayan por tandas. Si ninguna basta, las mejores geometrías se extienden a
    /// toda la copia.
    fn buscar_grupo(
        &self,
        versiones: &[VersionAlgoritmo],
        est: &Estimador,
        v: &Ventanas,
        contenidos: &[IdContenido],
        umbral: f64,
        mejor: &mut Option<Hallazgo>,
    ) -> bool {
        let perfil = versiones[0].perfil();
        let mut leidas: Vec<Vec<Leida>> = Vec::new();
        // (octava, centro de la ventana, geometría en esa octava).
        let mut vistas: Vec<(usize, (f64, f64), Candidata)> = Vec::new();
        let mut crecidas: Option<Vec<Leida>> = None;
        let tandas = versiones
            .iter()
            .flat_map(|v| contenidos.chunks(TANDA).map(move |t| (*v, t)));
        for (version, tanda) in tandas {
            let tablas = self.tablas(version, tanda);
            for i in 0..v.sitios.len() {
                if i == leidas.len() {
                    let w = v.ventana(i);
                    let g = est.estimar(&w.b, w.primera_octava);
                    let (o, (x0, y0, ancho, alto)) = v.sitios[i];
                    let centro = (
                        x0 as f64 + (ancho - 1) as f64 / 2.0,
                        y0 as f64 + (alto - 1) as f64 / 2.0,
                    );
                    let mover = Proyectiva::from(Afin {
                        t: [x0 as f64, y0 as f64],
                        ..Afin::IDENTIDAD
                    });
                    vistas.extend(g.iter().map(|c| {
                        let geo = mover.tras(&c.geo);
                        (o, centro, Candidata { geo, ..*c })
                    }));
                    leidas.push(
                        (g.iter())
                            .filter_map(|g| Self::leer(&w, &g.geo, perfil))
                            .collect(),
                    );
                }
                for g in &leidas[i] {
                    self.probar(g, &tablas, mejor);
                    if mejor.as_ref().is_some_and(|m| m.maximo >= umbral) {
                        return true;
                    }
                }
            }
            for g in crecidas.get_or_insert_with(|| Self::crecer(est, v, &mut vistas, perfil)) {
                self.probar(g, &tablas, mejor);
                if mejor.as_ref().is_some_and(|m| m.maximo >= umbral) {
                    return true;
                }
            }
        }
        false
    }

    /// Extiende a toda la copia las geometrías con mejor correlación con la plantilla.
    fn crecer(
        est: &Estimador,
        v: &Ventanas,
        vistas: &mut [(usize, (f64, f64), Candidata)],
        perfil: &Perfil,
    ) -> Vec<Leida> {
        if !est.parametros.extendida {
            return Vec::new();
        }
        vistas.sort_by(|a, b| b.2.fase.total_cmp(&a.2.fase));
        let mut lienzos: [Option<Lienzo>; OCTAVAS] = Default::default();
        (vistas.iter().take(CRECIDAS))
            .filter_map(|(o, centro, c)| {
                let l = lienzos[*o].get_or_insert_with(|| Lienzo::nuevo(&v.planos[*o]));
                l.centro = *centro;
                let (c, region) = est.crecer(l, c)?;
                Some(Leida {
                    suma: ciego::acumular_region(&l.plano, l.luma, &c.geo, region, perfil)?,
                    geo: Proyectiva::from(a_copia(*o, 0, 0)).tras(&c.geo),
                    foco: a_copia(*o, 0, 0).aplicar(centro.0, centro.1),
                })
            })
            .collect()
    }
}

/// El origen del mosaico corrido tantas teselas.
pub(crate) fn corrida(px: usize, py: usize) -> Proyectiva {
    Afin {
        t: [-((px * TESELA) as f64), -((py * TESELA) as f64)],
        ..Afin::IDENTIDAD
    }
    .into()
}

/// Detección ciega sobre RGB8. Solo recibe la copia, los identificadores de contenido candidatos y
/// las llaves: ni el original, ni el ataque, ni el comprador.
pub fn detectar_ciego_rgb(
    sospechosa: &image::RgbImage,
    contenidos: &[IdContenido],
    llaves: &[LlaveCliente],
) -> Deteccion {
    let hip = hipotesis(llaves.len(), contenidos.len());
    let umbral = ecc::umbral(hip);
    let ventanas = Ventanas::nuevas(color::luminancia(sospechosa));
    let mut mejor = None;
    for llave in llaves {
        if Lector::nuevo(llave).buscar(&ventanas, contenidos, umbral, &mut mejor) {
            break;
        }
    }
    Hallazgo::terminar(mejor, umbral, hip)
}

/// Ajusta a la copia entera la transformación de una detección ya hecha. La detección para en la primera
/// ventana que basta, y extrapolar desde 256 píxeles no alcanza para enderezar una foto. No cambia a quién
/// se acusa. `None` si la geometría salió del original o la copia no deja seguirla.
pub fn geometria_completa(
    copia: &image::RgbImage,
    d: &Deteccion,
    llave: &LlaveCliente,
) -> Option<Proyectiva> {
    let (geo, foco) = (d.transformacion?, d.foco?);
    let version = d.acusados.first()?.version;
    let luma = color::luminancia(copia);
    // La octava en que una unidad de la huella mide cerca de un píxel.
    let o = geo.inversa()?.aplicar(foco.0, foco.1);
    let o = (geo.afin_en(o.0, o.1).escala().log2().round().max(0.0) as usize).min(OCTAVAS - 1);
    let plano = (0..o).fold(luma, |p, _| ciego::reducir(&p));
    let a = Proyectiva::from(a_copia(o, 0, 0));
    let i = a.inversa()?;
    let est = Estimador::nuevo(&Plantilla::de_llave(llave, version), Parametros::default());
    let mut l = Lienzo::nuevo(&plano);
    l.centro = i.aplicar(foco.0, foco.1);
    let c = Candidata {
        geo: i.tras(&geo),
        magnitud: 0.0,
        fase: 0.0,
    };
    Some(a.tras(&est.crecer(&mut l, &c)?.0.geo))
}

/// Decodifica con geometrías dadas en vez de buscarlas. Solo sirve para medir qué pasa cuando el
/// registro falla: una geometría equivocada nunca debe acusar a otro comprador.
pub fn detectar_ciego_forzado(
    sospechosa: &image::RgbImage,
    contenidos: &[IdContenido],
    llave: &LlaveCliente,
    geometrias: &[Proyectiva],
) -> Deteccion {
    let hip = hipotesis(1, contenidos.len());
    let ventanas = Ventanas::nuevas(color::luminancia(sospechosa));
    let mut mejor = None;
    if !ventanas.sitios.is_empty() {
        let (lector, v) = (Lector::nuevo(llave), ventanas.ventana(0));
        let a_ventana = Proyectiva::from(v.a_copia)
            .inversa()
            .unwrap_or(Proyectiva::IDENTIDAD);
        for version in VersionAlgoritmo::CIEGAS.iter().copied().flatten() {
            let tablas = lector.tablas(*version, contenidos);
            for g in geometrias {
                if let Some(g) = Lector::leer(&v, &a_ventana.tras(g), version.perfil()) {
                    lector.probar(&g, &tablas, &mut mejor);
                }
            }
        }
    }
    Hallazgo::terminar(mejor, ecc::umbral(hip), hip)
}

/// Correlaciones de la versión actual en la geometría más probable según la plantilla, con la primera
/// posición del mosaico. No hay máximo sobre hipótesis: sirve para comprobar el sigma en inocentes.
pub fn suaves_ciegos_sin_busqueda(
    sospechosa: &image::RgbImage,
    contenido: &IdContenido,
    llave: &LlaveCliente,
) -> Option<Vec<f32>> {
    let ventanas = Ventanas::nuevas(color::luminancia(sospechosa));
    if ventanas.sitios.is_empty() {
        return None;
    }
    let v = ventanas.ventana(0);
    let version = VersionAlgoritmo::ACTUAL;
    let est = Estimador::nuevo(&Plantilla::de_llave(llave, version), Parametros::default());
    let g = est.estimar(&v.b, true).first()?.geo;
    let ens = Ensanchado::de_llave(version, llave, contenido);
    Some(ciego::acumular(&v.b, &g, version.perfil())?.suaves(&ens, 0, 0))
}
