//! Seno, coseno y logaritmo propios en f64, hechos solo con sumas, productos y divisiones.
//!
//! IEEE 754 fija el resultado exacto de `+`, `-`, `*`, `/` y la raíz, pero no el de las funciones
//! trascendentes: `sin` da bits distintos en la biblioteca de macOS y en la de Linux. Con estas
//! versiones, la misma semilla produce los mismos bytes en ARM y en x86, que es lo que comparan
//! las pruebas doradas (DEC-020, riesgo R-27).

const PI_2_ALTO: f64 = 1.570_796_326_734_125_6;
const PI_2_BAJO: f64 = 6.077_100_506_506_192e-11;

/// Seno y coseno para |x| < 1e6, con error absoluto menor que 1e-12.
pub fn seno_coseno(x: f64) -> (f64, f64) {
    let k = (x * std::f64::consts::FRAC_2_PI).round();
    let r = (x - k * PI_2_ALTO) - k * PI_2_BAJO;
    let r2 = r * r;
    // Taylor hasta r^17 y r^16: con |r| <= pi/4 el resto es menor que 1e-17.
    let (mut s, mut c) = (1.0f64, 1.0f64);
    for i in (1..=8).rev() {
        let n = (2 * i) as f64;
        s = 1.0 - s * r2 / (n * (n + 1.0));
        c = 1.0 - c * r2 / (n * (n - 1.0));
    }
    let s = s * r;
    match (k as i64).rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

pub(crate) fn seno(x: f64) -> f64 {
    seno_coseno(x).0
}

pub(crate) fn coseno(x: f64) -> f64 {
    seno_coseno(x).1
}

/// Logaritmo natural para `x` normal y positivo.
pub(crate) fn ln(x: f64) -> f64 {
    let bits = x.to_bits();
    let mut e = ((bits >> 52) & 0x7FF) as i64 - 1023;
    let mut m = f64::from_bits((bits & 0x000F_FFFF_FFFF_FFFF) | (1023u64 << 52));
    if m > std::f64::consts::SQRT_2 {
        m *= 0.5;
        e += 1;
    }
    let s = (m - 1.0) / (m + 1.0);
    let s2 = s * s;
    let mut t = 0.0;
    for i in (0..=11).rev() {
        t = t * s2 + 1.0 / (2 * i + 1) as f64;
    }
    2.0 * s * t + e as f64 * std::f64::consts::LN_2
}

/// Muestra gaussiana de media 0 y varianza 1 (Box-Muller).
pub fn gauss(rng: &mut crate::rng::Rng) -> f64 {
    let u1 = rng.uniforme().max(1e-300);
    let u2 = rng.uniforme();
    (-2.0 * ln(u1)).sqrt() * coseno(2.0 * std::f64::consts::PI * u2)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{propiedad, prueba::*};

    #[test]
    fn coincide_con_la_biblioteca() {
        propiedad!(
            "mate",
            10_000,
            |g| (g.real(-3000.0, 3000.0), g.real(1e-12, 1e6)),
            |&(x, y): &(f64, f64)| {
                let (s, c) = seno_coseno(x);
                exigir(
                    (s - x.sin()).abs() < 1e-12 && (c - x.cos()).abs() < 1e-12,
                    "seno o coseno",
                )?;
                exigir(
                    (ln(y) - y.ln()).abs() < 1e-13 * (1.0 + y.ln().abs()),
                    "logaritmo",
                )
            }
        );
    }

    #[test]
    fn gauss_normalizado() {
        let mut r = crate::rng::Rng::con_semilla(5);
        let v: Vec<f64> = (0..100_000).map(|_| gauss(&mut r)).collect();
        let m = v.iter().sum::<f64>() / v.len() as f64;
        let s = v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / v.len() as f64;
        assert!(m.abs() < 0.02 && (s - 1.0).abs() < 0.02);
    }
}
