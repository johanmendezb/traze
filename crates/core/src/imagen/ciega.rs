//! Detección ciega: geometría una sola vez por ventana, y luego cada contenido candidato (DEC-028).

use super::{Hallazgo, Prueba};
use crate::{
    acusar::Decodificador,
    afin::Afin,
    carga::VersionAlgoritmo,
    ciego::{self, Blanqueada, Estimador, Parametros, Suma},
    color, ecc,
    espectro::Ensanchado,
    plantilla::{Plantilla, TESELA},
    Deteccion, IdContenido, LlaveCliente, PlanoY,
};

const VENTANAS: usize = 5;
const OCTAVAS: usize = 2;
/// Posiciones del mosaico que la plantilla no distingue: se repite 4x4 veces dentro de él.
pub(crate) const FASES: usize = 16;

/// Geometrías que prueba como mucho una detección ciega con cada llave y contenido. El umbral se
/// corrige siempre por este máximo.
pub const GEOMETRIAS_CIEGAS: usize = VENTANAS * OCTAVAS * ciego::FINALISTAS * FASES;

/// Contenidos cuyas tablas se tienen en memoria a la vez.
pub(crate) const TANDA: usize = 128;

/// Contenidos candidatos que admite una detección.
pub const CONTENIDOS_MAXIMOS: usize = 10_000;

/// Umbral del modo ciego con `llaves` llaves y `contenidos` candidatos.
pub fn umbral_ciego(llaves: usize, contenidos: usize) -> f64 {
    ecc::umbral(hipotesis(llaves, contenidos))
}

fn hipotesis(llaves: usize, contenidos: usize) -> usize {
    GEOMETRIAS_CIEGAS * VersionAlgoritmo::CIEGAS.len() * llaves * contenidos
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
        let planos = [ciego::reducir(&copia), copia];
        let mut sitios = Vec::new();
        for k in 0..VENTANAS {
            for o in [1, 0] {
                let p: &PlanoY = &planos[o];
                if p.ancho >= ciego::LADO_MINIMO && p.alto >= ciego::LADO_MINIMO {
                    sitios.extend(esquinas(p, lado).get(k).map(|e| (o, *e)));
                }
            }
        }
        Self { planos, sitios }
    }

    fn ventana(&self, i: usize) -> Ventana {
        let (o, (x0, y0, w, h)) = self.sitios[i];
        let e = if o == 1 { 1.0 } else { 2.0 };
        Ventana {
            b: ciego::blanquear(&self.planos[o].recorte(x0, y0, w, h)),
            // El píxel i de la mitad es el centro de los píxeles 2i y 2i + 1 de la copia.
            a_copia: Afin {
                m: [e, 0.0, 0.0, e],
                t: [
                    e * x0 as f64 + 0.5 * (e - 1.0),
                    e * y0 as f64 + 0.5 * (e - 1.0),
                ],
            },
            primera_octava: o == 1,
        }
    }
}

/// Una geometría ya aplicada: los coeficientes de la ventana sumados por ranura del mosaico.
struct Leida {
    suma: Suma,
    /// Del original, módulo la tesela, a la copia.
    afin: Afin,
}

/// Tablas de un contenido con una versión del formato.
struct Tabla<'a> {
    version: VersionAlgoritmo,
    contenido: &'a IdContenido,
    ens: Ensanchado,
    codigo: Decodificador,
}

/// Lo que cambia con la llave: su plantilla. Es la misma en todas las versiones que la tienen, así que
/// la geometría se busca una sola vez.
pub(super) struct Lector<'a> {
    est: Estimador,
    llave: &'a LlaveCliente,
}

impl<'a> Lector<'a> {
    pub(super) fn nuevo(llave: &'a LlaveCliente) -> Self {
        Self {
            est: Estimador::nuevo(&Plantilla::de_llave(llave), Parametros::default()),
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
                codigo: Decodificador::de_llave(version, self.llave, contenido),
            })
            .collect()
    }

    fn leer(v: &Ventana, a: &Afin) -> Option<Leida> {
        Some(Leida {
            suma: ciego::acumular(&v.b, a)?,
            afin: v.a_copia.tras(a),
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
                    afin: g.afin.tras(&Afin {
                        t: [-((px * TESELA) as f64), -((py * TESELA) as f64)],
                        ..Afin::IDENTIDAD
                    }),
                    suaves,
                });
            }
        }
    }

    /// Recorre las ventanas hasta que alguna palabra llegue al umbral. Cada ventana se analiza una sola
    /// vez aunque los contenidos vayan por tandas. Una versión anterior solo se prueba si la actual no
    /// acusa: casi nunca hay que preparar sus tablas.
    pub(super) fn buscar(
        &self,
        v: &Ventanas,
        contenidos: &[IdContenido],
        umbral: f64,
        mejor: &mut Option<Hallazgo>,
    ) -> bool {
        let mut leidas: Vec<Vec<Leida>> = Vec::new();
        let tandas = VersionAlgoritmo::CIEGAS
            .iter()
            .flat_map(|v| contenidos.chunks(TANDA).map(move |t| (*v, t)));
        for (version, tanda) in tandas {
            let tablas = self.tablas(version, tanda);
            for i in 0..v.sitios.len() {
                if i == leidas.len() {
                    let v = v.ventana(i);
                    let g = self.est.estimar(&v.b, v.primera_octava);
                    leidas.push(g.iter().filter_map(|g| Self::leer(&v, &g.afin)).collect());
                }
                for g in &leidas[i] {
                    self.probar(g, &tablas, mejor);
                    if mejor.as_ref().is_some_and(|m| m.maximo >= umbral) {
                        return true;
                    }
                }
            }
        }
        false
    }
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

/// Decodifica con geometrías dadas en vez de buscarlas. Solo sirve para medir qué pasa cuando el
/// registro falla: una geometría equivocada nunca debe acusar a otro comprador.
pub fn detectar_ciego_forzado(
    sospechosa: &image::RgbImage,
    contenidos: &[IdContenido],
    llave: &LlaveCliente,
    geometrias: &[Afin],
) -> Deteccion {
    let hip = hipotesis(1, contenidos.len());
    let ventanas = Ventanas::nuevas(color::luminancia(sospechosa));
    let mut mejor = None;
    if !ventanas.sitios.is_empty() {
        let (lector, v) = (Lector::nuevo(llave), ventanas.ventana(0));
        let tablas: Vec<Vec<Tabla>> = VersionAlgoritmo::CIEGAS
            .iter()
            .map(|v| lector.tablas(*v, contenidos))
            .collect();
        let a_ventana = v.a_copia.inversa().unwrap_or(Afin::IDENTIDAD);
        for g in geometrias {
            if let Some(g) = Lector::leer(&v, &a_ventana.tras(g)) {
                for t in &tablas {
                    lector.probar(&g, t, &mut mejor);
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
    let g = Lector::nuevo(llave).est.estimar(&v.b, true).first()?.afin;
    let ens = Ensanchado::de_llave(VersionAlgoritmo::ACTUAL, llave, contenido);
    Some(ciego::acumular(&v.b, &g)?.suaves(&ens, 0, 0))
}
