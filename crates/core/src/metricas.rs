//! Invisibilidad: PSNR y SSIM sobre Y. Metas: PSNR >= 40 dB y SSIM >= 0,98.

use crate::PlanoY;

/// Las dos medidas solo tienen sentido entre planos del mismo tamaño y con todos sus datos.
fn comparables(a: &PlanoY, b: &PlanoY) -> bool {
    (a.ancho, a.alto) == (b.ancho, b.alto) && a.cabe() && b.cabe()
}

/// PSNR en dB para señales de 8 bits. Infinito si los planos son iguales y NaN si no se pueden comparar.
pub fn psnr(a: &PlanoY, b: &PlanoY) -> f64 {
    if !comparables(a, b) {
        return f64::NAN;
    }
    let (mut s, mut n) = (0f64, 0usize);
    for (x, y) in a.datos.iter().zip(&b.datos) {
        if x.is_finite() && y.is_finite() {
            let d = (*x - *y) as f64;
            s += d * d;
            n += 1;
        }
    }
    if n == 0 || s == 0.0 {
        return f64::INFINITY;
    }
    10.0 * (255.0f64 * 255.0 / (s / n as f64)).log10()
}

fn gauss_11() -> [f64; 11] {
    let mut k = [0f64; 11];
    for (i, v) in k.iter_mut().enumerate() {
        let x = i as f64 - 5.0;
        *v = (-x * x / (2.0 * 1.5 * 1.5)).exp();
    }
    let s: f64 = k.iter().sum();
    k.map(|v| v / s)
}

/// Filtro gaussiano 11x11 separable, solo en la región válida.
fn filtrar(d: &[f64], w: usize, h: usize) -> (Vec<f64>, usize, usize) {
    let k = gauss_11();
    let (vw, vh) = (w - 10, h - 10);
    let mut t = vec![0f64; vw * h];
    for y in 0..h {
        for x in 0..vw {
            t[y * vw + x] = (0..11).map(|i| k[i] * d[y * w + x + i]).sum();
        }
    }
    let mut o = vec![0f64; vw * vh];
    for y in 0..vh {
        for x in 0..vw {
            o[y * vw + x] = (0..11).map(|i| k[i] * t[(y + i) * vw + x]).sum();
        }
    }
    (o, vw, vh)
}

/// SSIM de Wang y otros: ventana gaussiana 11x11 con sigma 1,5, K1 = 0,01, K2 = 0,03, L = 255.
/// NaN si los planos no se pueden comparar.
pub fn ssim(a: &PlanoY, b: &PlanoY) -> f64 {
    if !comparables(a, b) {
        return f64::NAN;
    }
    let (w, h) = (a.ancho, a.alto);
    if w < 11 || h < 11 {
        return if a == b { 1.0 } else { 0.0 };
    }
    let x: Vec<f64> = a.datos.iter().map(|&v| v as f64).collect();
    let y: Vec<f64> = b.datos.iter().map(|&v| v as f64).collect();
    let xx: Vec<f64> = x.iter().map(|v| v * v).collect();
    let yy: Vec<f64> = y.iter().map(|v| v * v).collect();
    let xy: Vec<f64> = x.iter().zip(&y).map(|(p, q)| p * q).collect();
    let (mx, _, _) = filtrar(&x, w, h);
    let (my, _, _) = filtrar(&y, w, h);
    let (sxx, _, _) = filtrar(&xx, w, h);
    let (syy, _, _) = filtrar(&yy, w, h);
    let (sxy, _, _) = filtrar(&xy, w, h);
    let c1 = (0.01f64 * 255.0).powi(2);
    let c2 = (0.03f64 * 255.0).powi(2);
    let mut total = 0f64;
    for i in 0..mx.len() {
        let (ux, uy) = (mx[i], my[i]);
        let vx = sxx[i] - ux * ux;
        let vy = syy[i] - uy * uy;
        let cxy = sxy[i] - ux * uy;
        total +=
            ((2.0 * ux * uy + c1) * (2.0 * cxy + c2)) / ((ux * ux + uy * uy + c1) * (vx + vy + c2));
    }
    total / mx.len() as f64
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::rng::Rng;

    fn ruido(w: usize, h: usize, s: u64) -> PlanoY {
        let mut r = Rng::con_semilla(s);
        let mut p = PlanoY::nuevo(w, h);
        for v in p.datos.iter_mut() {
            *v = r.uniforme() as f32 * 255.0;
        }
        p
    }

    #[test]
    fn iguales() {
        let a = ruido(32, 32, 1);
        assert!(psnr(&a, &a).is_infinite());
        assert!((ssim(&a, &a) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn psnr_de_error_constante() {
        let a = ruido(16, 16, 2);
        let mut b = a.clone();
        for v in b.datos.iter_mut() {
            *v += 1.0;
        }
        assert!((psnr(&a, &b) - 48.1308).abs() < 1e-3);
    }

    #[test]
    fn ssim_baja_con_ruido() {
        let a = ruido(64, 64, 3);
        let n = ruido(64, 64, 4);
        let mut b = a.clone();
        for (v, e) in b.datos.iter_mut().zip(&n.datos) {
            *v += (e - 127.5) * 0.5;
        }
        let s = ssim(&a, &b);
        assert!(s < 0.95 && s > 0.0, "{s}");
    }
}
