//! Acusación por código de Tardos simétrico (Škorić y otros), DEC-008: 600 posiciones para 1.024
//! compradores y hasta 3 coludidos.
//!
//! Cada archivo tiene una probabilidad secreta por posición y cada comprador una palabra sorteada con
//! esas probabilidades. Al mezclar copias, la correlación de cada posición queda en algún punto entre
//! los valores de los coludidos. El puntaje simétrico suma esa correlación tal cual, con signo y sin
//! decidir bits: donde las copias difieren, el valor intermedio pesa menos, y donde coinciden pesa
//! todo.
//!
//! # Por qué el umbral vale también en una mezcla
//!
//! La palabra de un inocente nunca entró en la imagen. Dadas las probabilidades, es independiente de
//! las correlaciones, vengan de una copia, de un promedio, de regiones o de un archivo limpio. El
//! puntaje de un inocente es entonces una suma de variables independientes, acotadas y de media cero,
//! y la desigualdad de Kearns y Saul da `P(u > t) <= exp(-t^2 / 2)` sin suponer nada de la mezcla, del
//! ruido ni de la geometría elegida. Es la misma escala del código corrector (`ecc`), así que los
//! puntajes de todas las versiones se comparan entre sí.

pub mod calibracion;

use crate::{
    carga::{IdContenido, VersionAlgoritmo},
    ecc,
    llaves::{LlaveCliente, Proposito},
    mate,
    rng::Rng,
    sha256::Hmac,
};

/// Posiciones de la palabra.
pub const LONGITUD: usize = 600;
/// Palabras por archivo: los mismos índices de comprador que en las versiones anteriores.
pub const PALABRAS: usize = ecc::PALABRAS;
/// Recorte de la distribución arcoseno: las probabilidades van de `CORTE` a `1 - CORTE`. Elegido en la
/// bitácora de E8 para tres coludidos.
pub const CORTE: f64 = 0.3;
/// Coludidos para los que se diseñó el código.
pub const COLUDIDOS_MAXIMOS: usize = 3;
/// Cuántas pruebas más cuenta el umbral de los siguientes coludidos: los conjuntos de uno o dos
/// culpables ya hallados entre tres son seis.
const CONJUNTOS: usize = 8;

const BYTES: usize = LONGITUD / 8;

/// La palabra es la misma en las versiones 3 y 4: solo cambia cómo se escribe en la imagen.
fn secreto(llave: &LlaveCliente, c: &IdContenido) -> Hmac {
    Hmac::nuevo(&llave.derivar(VersionAlgoritmo::V3, c, Proposito::Tardos))
}

/// Probabilidades de un 1 por posición, en 1/65.536: arcoseno recortada.
pub fn sortear_probabilidades(rng: &mut Rng) -> Vec<u16> {
    // Con p = sen²(φ), φ uniforme da la arcoseno; el recorte de p es un recorte de φ.
    let a = arcoseno_de_raiz(CORTE);
    let b = std::f64::consts::FRAC_PI_2 - a;
    (0..LONGITUD)
        .map(|_| {
            let s = mate::seno(a + (b - a) * rng.uniforme());
            (s * s * 65536.0).round() as u16
        })
        .collect()
}

/// `asin(sqrt(p))` por bisección sobre el seno propio: mismo valor en toda máquina (R-27).
fn arcoseno_de_raiz(p: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, std::f64::consts::FRAC_PI_2);
    for _ in 0..60 {
        let m = 0.5 * (lo + hi);
        let s = mate::seno(m);
        if s * s < p {
            lo = m;
        } else {
            hi = m;
        }
    }
    lo
}

fn probabilidades(secreto: &Hmac) -> Vec<u16> {
    sortear_probabilidades(&mut Rng::desde_bytes(secreto.firmar(b"probabilidades")))
}

/// Palabra en bits, ocho posiciones por byte.
///
/// Cada comprador tiene su propia derivación HMAC. Si todas salieran de un solo generador, quien
/// reconstruyera un tramo de su palabra podría calcular las de los demás.
fn bits(secreto: &Hmac, prob: &[u16], indice: u16) -> [u8; BYTES] {
    let mut m = *b"palabra..";
    m[7..].copy_from_slice(&indice.to_le_bytes());
    let mut rng = Rng::desde_bytes(secreto.firmar(&m));
    let mut out = [0u8; BYTES];
    for (k, cuatro) in prob.chunks_exact(4).enumerate() {
        let v = rng.siguiente();
        for (i, p) in cuatro.iter().enumerate() {
            let uno = ((v >> (16 * i)) as u16) < *p;
            out[k / 2] |= (uno as u8) << (4 * (k % 2) + i);
        }
    }
    out
}

/// Palabra ±1 de un comprador. Se deriva de la llave, la versión, el contenido y el índice; no se
/// guarda nada por comprador.
pub fn palabra(llave: &LlaveCliente, c: &IdContenido, indice: u16) -> Vec<i8> {
    let s = secreto(llave, c);
    let b = bits(&s, &probabilidades(&s), indice);
    (0..LONGITUD)
        .map(|i| 2 * (b[i / 8] >> (i % 8) & 1) as i8 - 1)
        .collect()
}

/// Todas las palabras de un archivo, listas para puntuar.
pub struct Codigo {
    /// Probabilidad de un 1 por posición.
    prob: Vec<f64>,
    /// Aporte de un 0 y diferencia entre un 1 y un 0, por unidad de correlación.
    cero: Vec<f32>,
    salto: Vec<f32>,
    /// Varianza subgaussiana del aporte de cada posición (1 si la probabilidad es 1/2).
    cota: Vec<f64>,
    /// `byte * PALABRAS + comprador`.
    palabras: Vec<u8>,
}

impl Codigo {
    pub fn de_llave(llave: &LlaveCliente, c: &IdContenido) -> Self {
        let s = secreto(llave, c);
        let q = probabilidades(&s);
        let mut palabras = vec![0u8; BYTES * PALABRAS];
        for j in 0..PALABRAS {
            for (k, b) in bits(&s, &q, j as u16).iter().enumerate() {
                palabras[k * PALABRAS + j] = *b;
            }
        }
        let prob: Vec<f64> = q.iter().map(|v| *v as f64 / 65536.0).collect();
        let desv = |p: f64| (p * (1.0 - p)).sqrt();
        Self {
            cero: prob.iter().map(|p| (-p / desv(*p)) as f32).collect(),
            salto: prob.iter().map(|p| (1.0 / desv(*p)) as f32).collect(),
            cota: prob.iter().map(|p| cota_varianza(*p)).collect(),
            prob,
            palabras,
        }
    }

    /// Valor ±1 del comprador `j` en la posición `i`.
    pub fn valor(&self, j: usize, i: usize) -> f32 {
        let b = self.palabras[i / 8 * PALABRAS + j] >> (i % 8) & 1;
        2.0 * b as f32 - 1.0
    }

    /// Puntaje simétrico de todos los compradores, en sigmas. `None` si las correlaciones no traen
    /// energía.
    pub fn puntajes(&self, suaves: &[f32]) -> Option<Vec<f64>> {
        self.sumar(suaves, &self.cota)
    }

    /// El mismo puntaje dividido por la desviación exacta: varianza 1 en un inocente. No lleva cota de
    /// cola; sirve para comprobar la normalización y comparar con el umbral teórico de 4,75.
    pub fn puntajes_sin_cota(&self, suaves: &[f32]) -> Option<Vec<f64>> {
        self.sumar(suaves, &[1.0; LONGITUD])
    }

    fn sumar(&self, suaves: &[f32], varianza: &[f64]) -> Option<Vec<f64>> {
        if suaves.len() != LONGITUD {
            return None;
        }
        let e: f64 = (suaves.iter().zip(varianza))
            .map(|(z, v)| *z as f64 * *z as f64 * v)
            .sum();
        if !e.is_finite() || e < 1e-9 {
            return None;
        }
        let base: f64 = (suaves.iter().zip(&self.cero))
            .map(|(z, c)| (z * c) as f64)
            .sum();
        // Ocho posiciones a la vez: la suma de cada combinación de bits se calcula una sola vez.
        let mut total = vec![0f32; PALABRAS];
        for (k, fila) in self.palabras.chunks_exact(PALABRAS).enumerate() {
            let mut t = [0f32; 256];
            for i in 0..8 {
                let d = suaves[8 * k + i] * self.salto[8 * k + i];
                let (a, b) = t.split_at_mut(1 << i);
                for (b, a) in b.iter_mut().zip(a.iter()) {
                    *b = a + d;
                }
            }
            for (s, b) in total.iter_mut().zip(fila) {
                *s += t[*b as usize];
            }
        }
        let f = 1.0 / e.sqrt();
        Some(total.iter().map(|s| (*s as f64 + base) * f).collect())
    }

    /// Busca más coludidos una vez hallados `culpables`: quita de las correlaciones lo que ellos
    /// explican, con la parte común a todos los compradores, y vuelve a puntuar a los demás.
    ///
    /// Lo que queda sigue sin depender de la palabra de ningún inocente, así que la cota vale igual,
    /// contando los conjuntos posibles de culpables. Devuelve los nuevos con su puntaje.
    pub fn siguientes(
        &self,
        suaves: &[f32],
        culpables: &[usize],
        hipotesis: usize,
    ) -> Vec<(usize, f64)> {
        let t = ecc::umbral(hipotesis * CONJUNTOS);
        let mut todos = culpables.to_vec();
        let mut nuevos = Vec::new();
        while !todos.is_empty() && todos.len() < COLUDIDOS_MAXIMOS {
            let Some(p) = self.puntajes(&self.residuo(suaves, &todos)) else {
                break;
            };
            let mejor = (0..PALABRAS)
                .filter(|j| !todos.contains(j))
                .max_by(|a, b| p[*a].total_cmp(&p[*b]));
            match mejor {
                Some(j) if p[j] >= t => {
                    todos.push(j);
                    nuevos.push((j, p[j]));
                }
                _ => break,
            }
        }
        nuevos
    }

    /// Puntajes sin cota una vez quitado lo que explican los culpables reales. El benchmark comprueba con
    /// esto que los inocentes siguen normalizados al buscar más coludidos.
    pub fn puntajes_sin_cota_tras(&self, suaves: &[f32], culpables: &[usize]) -> Option<Vec<f64>> {
        self.puntajes_sin_cota(&self.residuo(suaves, culpables))
    }

    /// Correlaciones sin su proyección sobre la media del código y las palabras de `culpables`.
    fn residuo(&self, suaves: &[f32], culpables: &[usize]) -> Vec<f32> {
        let mut r: Vec<f64> = suaves.iter().map(|v| *v as f64).collect();
        let mut base: Vec<Vec<f64>> = Vec::new();
        let observada = |i: usize| (suaves[i] != 0.0) as u8 as f64;
        let media = (0..LONGITUD).map(|i| (2.0 * self.prob[i] - 1.0) * observada(i));
        let mut vectores = vec![media.collect::<Vec<f64>>()];
        for j in culpables {
            let v = (0..LONGITUD).map(|i| self.valor(*j, i) as f64 * observada(i));
            vectores.push(v.collect());
        }
        let punto = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        for mut v in vectores {
            for b in &base {
                let k = punto(&v, b);
                v.iter_mut().zip(b).for_each(|(x, y)| *x -= k * y);
            }
            let n = punto(&v, &v).sqrt();
            if n < 1e-6 {
                continue;
            }
            v.iter_mut().for_each(|x| *x /= n);
            let k = punto(&r, &v);
            r.iter_mut().zip(&v).for_each(|(x, y)| *x -= k * y);
            base.push(v);
        }
        r.iter().map(|v| *v as f32).collect()
    }
}

/// Varianza de la gaussiana que acota la cola de un aporte de media 0 y varianza 1 que toma dos
/// valores con probabilidades `p` y `1 - p` (Kearns y Saul).
fn cota_varianza(p: f64) -> f64 {
    let d = 1.0 - 2.0 * p;
    if d.abs() < 1e-3 {
        return 1.0 + d * d; // la fórmula se indetermina en 1/2; esto queda por encima
    }
    d / (2.0 * mate::ln((1.0 - p) / p)) / (p * (1.0 - p))
}

/// Cota para el puntaje de un coludido hallado en [`Codigo::siguientes`].
pub fn cota_falsa_siguiente(puntaje: f64, hipotesis: usize) -> f64 {
    ecc::cota_falsa(puntaje, hipotesis * CONJUNTOS)
}

/// Palabra que se embebe para el comprador `indice` en cada versión.
pub fn palabra_de(v: VersionAlgoritmo, llave: &LlaveCliente, c: &IdContenido, id: u16) -> Vec<i8> {
    match v {
        VersionAlgoritmo::V1 | VersionAlgoritmo::V2 => ecc::codificar_valor(id),
        VersionAlgoritmo::V3 | VersionAlgoritmo::V4 => palabra(llave, c, id),
    }
}

/// Cómo se puntúan los compradores en cada versión del formato.
pub enum Decodificador {
    /// Versiones 1 y 2: código corrector, una sola copia.
    Corrector,
    /// Versión 3.
    Tardos(Codigo),
}

impl Decodificador {
    pub fn de_llave(v: VersionAlgoritmo, llave: &LlaveCliente, c: &IdContenido) -> Self {
        match v {
            VersionAlgoritmo::V1 | VersionAlgoritmo::V2 => Self::Corrector,
            VersionAlgoritmo::V3 | VersionAlgoritmo::V4 => Self::Tardos(Codigo::de_llave(llave, c)),
        }
    }

    pub fn puntajes(&self, suaves: &[f32]) -> Option<Vec<f64>> {
        match self {
            Self::Corrector => ecc::puntajes(suaves),
            Self::Tardos(c) => c.puntajes(suaves),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{carga::IdLlave, mate::gauss, propiedad, prueba::*};

    const C: IdContenido = IdContenido([1; 32]);

    fn llave(s: u64) -> LlaveCliente {
        let mut r = Rng::con_semilla(s);
        let mut b = [0u8; 32];
        b.iter_mut().for_each(|v| *v = r.siguiente() as u8);
        LlaveCliente::desde_bytes(b)
    }

    #[test]
    fn mil_palabras_distintas_y_reproducibles() {
        let k = llave(1);
        let c = Codigo::de_llave(&k, &C);
        let mut vistas = std::collections::HashSet::new();
        for j in 0..PALABRAS {
            let p = palabra(&k, &C, j as u16);
            assert_eq!(p, palabra(&k, &C, j as u16));
            assert!((0..LONGITUD).all(|i| p[i] as f32 == c.valor(j, i)));
            assert!(vistas.insert(p));
        }
        // Otra llave, otro identificador u otro contenido dan otra palabra.
        let otra = LlaveCliente::nueva(IdLlave(1), [9; 32]);
        for (k, c) in [(&llave(2), C), (&k, IdContenido([2; 32])), (&otra, C)] {
            assert!(!vistas.contains(&palabra(k, &c, 7)));
        }
    }

    /// Kolmogorov-Smirnov contra la arcoseno recortada, con 100.200 muestras.
    #[test]
    fn probabilidades_con_forma_arcoseno() {
        let mut r = Rng::con_semilla(3);
        let mut v: Vec<f64> = (0..167)
            .flat_map(|_| sortear_probabilidades(&mut r))
            .map(|q| q as f64 / 65536.0)
            .collect();
        v.sort_by(|a, b| a.total_cmp(b));
        let a = CORTE.sqrt().asin();
        let b = std::f64::consts::FRAC_PI_2 - a;
        let n = v.len() as f64;
        let d = v.iter().enumerate().fold(0f64, |d, (i, p)| {
            let f = (p.sqrt().asin() - a) / (b - a);
            d.max((f - i as f64 / n).abs())
        });
        // Al 1 % de significancia, 1,63 / sqrt(n).
        assert!(d < 1.63 / n.sqrt(), "{d}");
        assert!(v[0] >= CORTE - 1e-4 && v[v.len() - 1] <= 1.0 - CORTE + 1e-4);
    }

    #[test]
    fn cada_posicion_respeta_su_probabilidad() {
        let c = Codigo::de_llave(&llave(4), &C);
        let mut chi = 0.0;
        for i in 0..LONGITUD {
            let unos = (0..PALABRAS).filter(|j| c.valor(*j, i) > 0.0).count() as f64;
            let (n, p) = (PALABRAS as f64, c.prob[i]);
            chi += (unos - n * p).powi(2) / (n * p * (1.0 - p));
        }
        // Chi cuadrado de 600 grados: media 600, desviación 34,6.
        assert!((chi - 600.0).abs() < 5.0 * 34.6, "{chi}");
    }

    /// La tabla por bytes da lo mismo que la definición.
    #[test]
    fn puntaje_igual_a_la_definicion() {
        let c = Codigo::de_llave(&llave(5), &C);
        let mut r = Rng::con_semilla(6);
        let z: Vec<f32> = (0..LONGITUD).map(|_| gauss(&mut r) as f32).collect();
        let v = c.puntajes_sin_cota(&z).unwrap();
        let n = z.iter().map(|z| (z * z) as f64).sum::<f64>().sqrt();
        for j in (0..PALABRAS).step_by(37) {
            let s: f64 = (0..LONGITUD)
                .map(|i| {
                    let p = c.prob[i];
                    let u = if c.valor(j, i) > 0.0 {
                        ((1.0 - p) / p).sqrt()
                    } else {
                        -(p / (1.0 - p)).sqrt()
                    };
                    z[i] as f64 * u
                })
                .sum();
            assert!((s / n - v[j]).abs() < 1e-3, "{j}");
        }
    }

    /// La cota de Kearns y Saul contra la función generatriz exacta.
    #[test]
    fn la_cota_domina_la_generatriz() {
        propiedad!(
            "cota de varianza",
            10_000,
            |g| (g.real(CORTE, 1.0 - CORTE), g.real(-30.0, 30.0)),
            |&(p, l): &(f64, f64)| {
                if !(CORTE..=1.0 - CORTE).contains(&p) {
                    return Ok(());
                }
                let d = (p * (1.0 - p)).sqrt();
                let g = p * (l * (1.0 - p) / d).exp() + (1.0 - p) * (-l * p / d).exp();
                exigir(
                    g.ln() <= l * l * cota_varianza(p) / 2.0 + 1e-9,
                    "la cota queda por debajo",
                )
            }
        );
    }

    fn mezcla(c: &Codigo, ids: &[usize], pesos: &[f32], ruido: f64, r: &mut Rng) -> Vec<f32> {
        (0..LONGITUD)
            .map(|i| {
                let m: f32 = ids.iter().zip(pesos).map(|(j, w)| w * c.valor(*j, i)).sum();
                m + (ruido * gauss(r)) as f32
            })
            .collect()
    }

    /// Los inocentes de una mezcla tienen media 0 y varianza 1 con la desviación exacta, y su cola no
    /// pasa la cota. Copia única, promedio de 2 y de 3, y una copia por posición.
    #[test]
    fn inocentes_normalizados_en_mezclas() {
        for caso in 0..4u64 {
            let (mut n, mut s, mut s2, mut cola) = (0f64, 0f64, 0f64, 0usize);
            for k in 0..60 {
                let mut r = Rng::con_semilla(100 * caso + k);
                let c = Codigo::de_llave(&llave(1000 * caso + k), &C);
                let z = match caso {
                    0 => mezcla(&c, &[0], &[1.0], 0.4, &mut r),
                    1 => mezcla(&c, &[0, 1], &[0.5, 0.5], 0.4, &mut r),
                    2 => mezcla(&c, &[0, 1, 2], &[0.34, 0.33, 0.33], 0.4, &mut r),
                    _ => (0..LONGITUD)
                        .map(|i| c.valor((r.siguiente() % 3) as usize, i))
                        .collect(),
                };
                let p = c.puntajes_sin_cota(&z).unwrap();
                for u in &p[3..] {
                    n += 1.0;
                    s += u;
                    s2 += u * u;
                }
                cola += c.puntajes(&z).unwrap()[3..]
                    .iter()
                    .filter(|u| **u > 4.0)
                    .count();
            }
            let var = s2 / n - (s / n) * (s / n);
            assert!((s / n).abs() < 0.03 && (var - 1.0).abs() < 0.05, "{var}");
            assert!((cola as f64) <= n * (-8.0f64).exp(), "{caso}: {cola}");
        }
    }

    #[test]
    fn halla_a_los_tres_coludidos() {
        let mut hallados = 0;
        for k in 0..20 {
            let mut r = Rng::con_semilla(k);
            let c = Codigo::de_llave(&llave(50 + k), &C);
            let z = mezcla(&c, &[5, 600, 1023], &[0.45, 0.3, 0.25], 0.15, &mut r);
            let p = c.puntajes(&z).unwrap();
            let j = (0..PALABRAS)
                .max_by(|a, b| p[*a].total_cmp(&p[*b]))
                .unwrap();
            assert!(p[j] > ecc::umbral(1000));
            let mut v = vec![j];
            v.extend(c.siguientes(&z, &[j], 1000).iter().map(|x| x.0));
            assert!(v.iter().all(|j| [5, 600, 1023].contains(j)), "{v:?}");
            hallados += v.len();
        }
        assert!(hallados > 50, "{hallados}");
    }

    #[test]
    fn copia_unica_no_agrega_a_nadie_e_invertida_no_acusa() {
        for k in 0..20 {
            let c = Codigo::de_llave(&llave(80 + k), &C);
            let z = mezcla(&c, &[9], &[1.0], 0.3, &mut Rng::con_semilla(k));
            assert!(c.siguientes(&z, &[9], 1).is_empty());
            let n: Vec<f32> = z.iter().map(|v| -v).collect();
            assert!(c.puntajes(&n).unwrap().iter().all(|u| *u < ecc::umbral(1)));
        }
    }

    #[test]
    fn entrada_vacia_o_nula() {
        let c = Codigo::de_llave(&llave(1), &C);
        assert!(c.puntajes(&[0.0; LONGITUD]).is_none());
        assert!(c.puntajes(&[1.0; 512]).is_none());
        assert!(c.puntajes(&[f32::NAN; LONGITUD]).is_none());
        // Sin residuo tras quitar a los culpables no hay a quién más acusar.
        let z: Vec<f32> = (0..LONGITUD).map(|i| c.valor(3, i)).collect();
        assert!(c.siguientes(&z, &[3], 1).is_empty());
    }
}
