//! Detección ciega de video: evidencia sumada entre cuadros con una sola geometría para todo el clip.
//!
//! La copia pasó por el mismo recorte y la misma escala en todos sus cuadros, así que la plantilla cae en el
//! mismo sitio en cada uno. Promediar las ventanas ya blanqueadas la refuerza y atenúa la escena que se
//! mueve; la geometría sale de ese promedio. Después se suman las correlaciones de la carga de cada
//! cuadro, y solo esa suma se compara con el umbral.
//!
//! # Por qué los cuadros parecidos no inflan el puntaje
//!
//! Dos cuadros vecinos traen casi la misma escena y su evidencia no es independiente. Sumar un puntaje por
//! cuadro y dividir por la raíz del número de cuadros supondría que sí, y acusaría a inocentes. Aquí se
//! suman las correlaciones con signo por posición de la palabra y se normaliza una vez, por la energía de
//! la suma. La cota de `acusar` solo pide que esas 600 sumas no dependan de la palabra del inocente, y
//! eso se cumple con cualquier dependencia entre cuadros.

use super::{Clip, Parejo};
use crate::{
    acusar::Decodificador,
    afin::Afin,
    carga::{IdContenido, VersionAlgoritmo},
    ciego::{self, Blanqueada, Estimador, Parametros, Suma},
    ecc,
    espectro::Ensanchado,
    imagen::{
        ciega::{a_copia, corrida, esquinas, CONTENIDOS_MAXIMOS, FASES, TANDA},
        Hallazgo, Prueba,
    },
    llaves::LlaveCliente,
    mascara::Perfil,
    plantilla::Plantilla,
    proyectiva::Proyectiva,
    Deteccion, Error, PlanoY, Resultado,
};

/// Cuadros que se miran como mucho.
pub const CUADROS: usize = 60;
/// Intentos en orden: ventana (0 es la central, de 1 a 4 las de los cuadrantes) y cuadros que se suman. Son
/// fijos: cada uno cuenta en el umbral aunque no llegue a hacerse.
const INTENTOS: [(usize, usize); 7] = [
    (0, 5),
    (0, 20),
    (1, 10),
    (2, 10),
    (3, 10),
    (4, 10),
    (0, CUADROS),
];
/// Copia entera, a la mitad y a un cuarto. La última solo hace falta si la copia es más grande que la
/// huella, y se mira en la ventana central.
const OCTAVAS: usize = 3;
const LADO_MINIMO_CUARTO: usize = 96;
/// Ventanas con octava de los siete intentos: tres miran la central, y cuatro, un cuadrante.
const SITIOS: usize = 2 * INTENTOS.len() + 3;
/// Versiones que se prueban en video, cada una con su plantilla. La 2 nunca se escribió en un clip.
pub(super) const VERSIONES: [VersionAlgoritmo; 2] = [VersionAlgoritmo::V4, VersionAlgoritmo::V3];
/// Hipótesis que prueba como mucho una detección con cada llave y contenido.
pub const HIPOTESIS: usize = SITIOS * ciego::FINALISTAS * FASES * VERSIONES.len();

/// Umbral del modo ciego en video.
pub fn umbral(llaves: usize, contenidos: usize) -> f64 {
    ecc::umbral(HIPOTESIS * llaves * contenidos)
}

/// Hasta `k` cuadros repartidos por todo el clip. Los primeros 5 y los primeros 20 también lo están.
pub(super) fn repartir(cuadros: usize, k: usize) -> Vec<usize> {
    let m = cuadros.min(k);
    let mut v: Vec<usize> = (0..m).collect();
    v.sort_by_key(|i| (i % 12 != 6, i % 3 != 0, *i));
    v.iter().map(|i| (2 * i + 1) * cuadros / (2 * m)).collect()
}

/// Una ventana en la misma posición de varios cuadros.
struct Pila {
    a_copia: Afin,
    ventanas: Vec<Blanqueada>,
}

/// Ventanas ya blanqueadas, por octava y posición. Se llenan a medida que hacen falta.
pub(super) struct Lectura<'a> {
    clip: &'a mut dyn Clip,
    orden: Vec<usize>,
    planos: Vec<PlanoY>,
    pilas: Vec<Pila>,
}

impl<'a> Lectura<'a> {
    pub(super) fn nueva(clip: &'a mut dyn Clip) -> Self {
        let orden = repartir(clip.cuadros(), CUADROS);
        Self {
            clip,
            orden,
            planos: Vec::new(),
            pilas: Vec::new(),
        }
    }

    fn cuadro(&mut self, k: usize) -> Resultado<&PlanoY> {
        while self.planos.len() <= k {
            let p = self.clip.luma(self.orden[self.planos.len()])?;
            self.planos.push(p);
        }
        Ok(&self.planos[k])
    }

    /// La pila `(sitio, octava)` con al menos `n` cuadros, o los que haya. `None` si la ventana no existe.
    fn pila(&mut self, sitio: usize, octava: usize, n: usize) -> Resultado<Option<&Pila>> {
        if self.pilas.is_empty() {
            self.pilas = (0..5 * OCTAVAS)
                .map(|_| Pila {
                    a_copia: Afin::IDENTIDAD,
                    ventanas: Vec::new(),
                })
                .collect();
        }
        let n = n.min(self.orden.len());
        let lado = Parametros::default().ventana;
        let q = sitio * OCTAVAS + octava;
        for k in self.pilas[q].ventanas.len()..n {
            let p = self.cuadro(k)?;
            let mut reducido = None;
            for _ in 0..octava {
                reducido = Some(ciego::reducir(reducido.as_ref().unwrap_or(p)));
            }
            let p = reducido.as_ref().unwrap_or(p);
            let minimo = if octava < 2 {
                ciego::LADO_MINIMO
            } else {
                LADO_MINIMO_CUARTO
            };
            if p.ancho.min(p.alto) < minimo || (octava == 2 && sitio > 0) {
                return Ok(None);
            }
            let Some(&(x0, y0, w, h)) = esquinas(p, lado).get(sitio) else {
                return Ok(None);
            };
            let b = ciego::blanquear(&p.recorte(x0, y0, w, h));
            self.pilas[q].a_copia = a_copia(octava, x0, y0);
            self.pilas[q].ventanas.push(b);
        }
        Ok(Some(&self.pilas[q]))
    }
}

impl Pila {
    /// Promedio de las primeras `n` ventanas. Solo sirve para buscar la geometría.
    fn promedio(&self, n: usize) -> Blanqueada {
        let v = &self.ventanas[..n.min(self.ventanas.len())];
        let k = 1.0 / v.len() as f32;
        let medio = |f: fn(&Blanqueada) -> &[f32]| {
            let mut s = vec![0f32; f(&v[0]).len()];
            for b in v {
                s.iter_mut().zip(f(b)).for_each(|(s, x)| *s += k * x);
            }
            s
        };
        let plano = |datos| PlanoY {
            ancho: v[0].plano.ancho,
            alto: v[0].plano.alto,
            datos,
        };
        // Al promediar, el ruido de la potencia baja con la raíz del número de cuadros. La búsqueda espera
        // desviación 1.
        let g = (v.len() as f32).sqrt();
        let mut potencia = medio(|b| &b.potencia);
        potencia.iter_mut().for_each(|p| *p = 1.0 + g * (*p - 1.0));
        Blanqueada {
            plano: plano(medio(|b| &b.plano.datos)),
            luma: plano(medio(|b| &b.luma.datos)),
            potencia,
            n: v[0].n,
        }
    }

    /// Suma de los coeficientes de las primeras `n` ventanas en una geometría.
    fn sumar(&self, a: &Proyectiva, n: usize, p: &Perfil) -> Option<Suma> {
        let mut total: Option<Suma> = None;
        for b in &self.ventanas[..n.min(self.ventanas.len())] {
            let s = ciego::acumular(b, a, p)?;
            match &mut total {
                None => total = Some(s),
                Some(t) => (t.ranuras.iter_mut().zip(&s.ranuras)).for_each(|(t, v)| *t += v),
            }
        }
        total
    }
}

/// Transformaciones más probables del original a la copia según la plantilla de una llave y una versión, con
/// los primeros `n` cuadros. No mira el contenido ni la carga.
pub(super) fn geometrias(
    l: &mut Lectura,
    llave: &LlaveCliente,
    version: VersionAlgoritmo,
    n: usize,
) -> Resultado<Vec<Afin>> {
    let est = Estimador::nuevo(&Plantilla::de_llave(llave, version), Parametros::default());
    let mut v = Vec::new();
    for octava in 0..OCTAVAS {
        if let Some(p) = l.pila(0, octava, n)? {
            let c = est.estimar(&p.promedio(n), octava == 0);
            v.extend((c.iter()).map(|c| (c.fase, p.a_copia.tras(&c.geo.afin_en(0.0, 0.0)))));
        }
    }
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(v.into_iter().map(|x| x.1).collect())
}

struct Tabla {
    version: VersionAlgoritmo,
    ens: Ensanchado,
    codigo: Decodificador,
}

impl Tabla {
    fn nueva(v: VersionAlgoritmo, llave: &LlaveCliente, c: &IdContenido) -> Self {
        Self {
            version: v,
            ens: Ensanchado::de_llave(v, llave, c),
            codigo: Decodificador::de_llave(v, llave, c),
        }
    }
}

/// Busca con todas las llaves, versiones y contenidos hasta que alguna palabra llegue al umbral.
pub(super) fn buscar(
    l: &mut Lectura,
    contenidos: &[IdContenido],
    llaves: &[LlaveCliente],
    umbral: f64,
    mejor: &mut Option<Hallazgo>,
) -> Resultado<bool> {
    for (llave, version) in (llaves.iter()).flat_map(|k| VERSIONES.map(|v| (k, v))) {
        if buscar_version(l, contenidos, llave, version, umbral, mejor)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn buscar_version(
    l: &mut Lectura,
    contenidos: &[IdContenido],
    llave: &LlaveCliente,
    version: VersionAlgoritmo,
    umbral: f64,
    mejor: &mut Option<Hallazgo>,
) -> Resultado<bool> {
    let est = Estimador::nuevo(&Plantilla::de_llave(llave, version), Parametros::default());
    let guardar = contenidos.len() <= TANDA;
    let mut tablas: Vec<Tabla> = Vec::new();
    let mut hechos = std::collections::HashSet::new();
    for (sitio, n) in INTENTOS {
        for octava in 0..OCTAVAS {
            let Some(pila) = l.pila(sitio, octava, n)? else {
                continue;
            };
            // En un clip corto varios intentos verían los mismos cuadros.
            let n = n.min(pila.ventanas.len());
            if n == 0 || !hechos.insert((sitio, octava, n)) {
                continue;
            }
            let g = est.estimar(&pila.promedio(n), octava == 0);
            for c in &g {
                let Some(suma) = pila.sumar(&c.geo, n, version.perfil()) else {
                    continue;
                };
                let geo = Proyectiva::from(pila.a_copia).tras(&c.geo);
                for (i, contenido) in contenidos.iter().enumerate() {
                    let suelta;
                    let t = if guardar {
                        if i == tablas.len() {
                            tablas.push(Tabla::nueva(version, llave, contenido));
                        }
                        &tablas[i]
                    } else {
                        suelta = Tabla::nueva(version, llave, contenido);
                        &suelta
                    };
                    probar(&suma, t, llave, contenido, &geo, mejor);
                    if mejor.as_ref().is_some_and(|m| m.maximo >= umbral) {
                        return Ok(true);
                    }
                }
            }
        }
    }
    Ok(false)
}

/// Prueba las posiciones del mosaico que la plantilla no distingue.
fn probar(
    suma: &Suma,
    t: &Tabla,
    llave: &LlaveCliente,
    contenido: &IdContenido,
    geo: &Proyectiva,
    mejor: &mut Option<Hallazgo>,
) {
    for k in 0..FASES {
        let (px, py) = (k % 4, k / 4);
        let suaves = suma.suaves(&t.ens, px, py);
        let Some(p) = t.codigo.puntajes(&suaves) else {
            continue;
        };
        Hallazgo::proponer(mejor, p, || Prueba {
            version: t.version,
            llave: llave.clone(),
            contenido: *contenido,
            geometria: None,
            geo: geo.tras(&corrida(px, py)),
            suaves,
        });
    }
}

pub(super) fn comprobar(contenidos: &[IdContenido], llaves: &[LlaveCliente]) -> Resultado<()> {
    if llaves.is_empty() {
        return Err(Error::FormatoInvalido("falta al menos una llave".into()));
    }
    if contenidos.is_empty() {
        return Err(Error::FormatoInvalido(
            "falta el identificador de contenido".into(),
        ));
    }
    if contenidos.len() > CONTENIDOS_MAXIMOS {
        return Err(Error::Limite(format!(
            "el modo ciego admite hasta {CONTENIDOS_MAXIMOS} contenidos candidatos"
        )));
    }
    Ok(())
}

/// Detección ciega de un clip. Recibe la copia, los contenidos candidatos y las llaves, y nada del ataque
/// ni del comprador.
pub fn detectar(
    copia: &mut dyn Clip,
    contenidos: &[IdContenido],
    llaves: &[LlaveCliente],
) -> Resultado<Deteccion> {
    comprobar(contenidos, llaves)?;
    let copia = &mut Parejo::nuevo(copia);
    let hip = HIPOTESIS * llaves.len() * contenidos.len();
    let t = ecc::umbral(hip);
    let mut mejor = None;
    if copia.cuadros() > 0 {
        buscar(
            &mut Lectura::nueva(copia),
            contenidos,
            llaves,
            t,
            &mut mejor,
        )?;
    }
    Ok(Hallazgo::terminar(mejor, t, hip))
}

/// Coeficientes de cada uno de los `n` cuadros en la geometría sin cambios, para estudiar con muchas llaves
/// el puntaje acumulado de un mismo clip (`Suma::suaves` con cada tabla).
pub fn sumas_por_cuadro(copia: &mut dyn Clip, n: usize) -> Resultado<Vec<Suma>> {
    let mut l = Lectura::nueva(copia);
    let Some(p) = l.pila(0, 0, n)? else {
        return Ok(Vec::new());
    };
    let g = p.a_copia.inversa().map(Proyectiva::from);
    let perfil = VersionAlgoritmo::ACTUAL.perfil();
    Ok((p.ventanas.iter())
        .filter_map(|b| ciego::acumular(b, &g?, perfil))
        .collect())
}
