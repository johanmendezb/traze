//! Remuestreo propio, separable, con núcleo triangular (bilineal) que se ensancha al reducir para
//! filtrar el aliasing. Se usa en el ataque de escala y en la realineación del modo informado, con
//! la misma convención de centros de píxel: la muestra de salida `i` cae en
//! `(i + 0.5) * entrada / salida - 0.5` de la entrada, así que escalar por `s` y luego por `1/s`
//! vuelve a la rejilla original sin desplazamiento.

use crate::PlanoY;

struct Pesos {
    inicio: Vec<usize>,
    pesos: Vec<Vec<f32>>,
}

fn pesos_eje(entrada: usize, salida: usize) -> Pesos {
    let escala = salida as f64 / entrada as f64;
    let soporte = if escala < 1.0 { 1.0 / escala } else { 1.0 };
    let mut inicio = Vec::with_capacity(salida);
    let mut pesos = Vec::with_capacity(salida);
    for i in 0..salida {
        let c = (i as f64 + 0.5) / escala - 0.5;
        let a = (c - soporte).floor() as isize + 1;
        let b = (c + soporte).ceil() as isize - 1;
        let mut w = Vec::new();
        let mut idx = Vec::new();
        for j in a..=b.max(a) {
            let p = 1.0 - ((j as f64 - c).abs() / soporte);
            if p > 0.0 {
                w.push(p);
                idx.push(j.clamp(0, entrada as isize - 1) as usize);
            }
        }
        if w.is_empty() {
            w.push(1.0);
            idx.push((c.round() as isize).clamp(0, entrada as isize - 1) as usize);
        }
        let suma: f64 = w.iter().sum();
        // Guardamos pesos densos desde el índice mínimo para un bucle simple.
        let lo = *idx.iter().min().unwrap();
        let hi = *idx.iter().max().unwrap();
        let mut denso = vec![0f32; hi - lo + 1];
        for (p, j) in w.iter().zip(&idx) {
            denso[j - lo] += (p / suma) as f32;
        }
        inicio.push(lo);
        pesos.push(denso);
    }
    Pesos { inicio, pesos }
}

/// Redimensiona un plano de `ancho x alto` a `nuevo_ancho x nuevo_alto`.
pub fn redimensionar(
    datos: &[f32],
    ancho: usize,
    alto: usize,
    nuevo_ancho: usize,
    nuevo_alto: usize,
) -> Vec<f32> {
    assert_eq!(datos.len(), ancho * alto);
    let px = pesos_eje(ancho, nuevo_ancho);
    let py = pesos_eje(alto, nuevo_alto);
    // Horizontal.
    let mut tmp = vec![0f32; nuevo_ancho * alto];
    for y in 0..alto {
        let fila = &datos[y * ancho..(y + 1) * ancho];
        let dst = &mut tmp[y * nuevo_ancho..(y + 1) * nuevo_ancho];
        for (x, d) in dst.iter_mut().enumerate() {
            let s = px.inicio[x];
            *d = px.pesos[x].iter().zip(&fila[s..]).map(|(w, v)| w * v).sum();
        }
    }
    // Vertical.
    let mut out = vec![0f32; nuevo_ancho * nuevo_alto];
    for y in 0..nuevo_alto {
        let s = py.inicio[y];
        let dst = &mut out[y * nuevo_ancho..(y + 1) * nuevo_ancho];
        for (k, w) in py.pesos[y].iter().enumerate() {
            let fila = &tmp[(s + k) * nuevo_ancho..(s + k + 1) * nuevo_ancho];
            for (d, v) in dst.iter_mut().zip(fila) {
                *d += w * v;
            }
        }
    }
    out
}

pub fn redimensionar_plano(y: &PlanoY, nuevo_ancho: usize, nuevo_alto: usize) -> PlanoY {
    PlanoY {
        ancho: nuevo_ancho,
        alto: nuevo_alto,
        datos: redimensionar(&y.datos, y.ancho, y.alto, nuevo_ancho, nuevo_alto),
    }
}

/// Redimensiona una imagen RGB8 canal por canal.
pub fn redimensionar_rgb(
    img: &image::RgbImage,
    nuevo_ancho: u32,
    nuevo_alto: u32,
) -> image::RgbImage {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let (nw, nh) = (nuevo_ancho as usize, nuevo_alto as usize);
    let mut out = image::RgbImage::new(nuevo_ancho, nuevo_alto);
    for c in 0..3 {
        let canal: Vec<f32> = img
            .as_raw()
            .iter()
            .skip(c)
            .step_by(3)
            .map(|&v| v as f32)
            .collect();
        let r = redimensionar(&canal, w, h, nw, nh);
        for (p, v) in out.as_mut().iter_mut().skip(c).step_by(3).zip(r) {
            *p = v.round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn identidad_si_no_cambia_tamano() {
        let d: Vec<f32> = (0..64).map(|i| i as f32).collect();
        let r = redimensionar(&d, 8, 8, 8, 8);
        for (a, b) in d.iter().zip(&r) {
            assert!((a - b).abs() < 1e-4);
        }
    }

    #[test]
    fn constante_sigue_constante() {
        let d = vec![77f32; 30 * 20];
        for (nw, nh) in [(15, 10), (45, 30), (60, 40), (23, 17)] {
            let r = redimensionar(&d, 30, 20, nw, nh);
            assert!(r.iter().all(|v| (v - 77.0).abs() < 1e-3));
        }
    }

    #[test]
    fn subir_y_bajar_conserva_frecuencias_bajas() {
        let (w, h) = (64, 64);
        let d: Vec<f32> = (0..w * h)
            .map(|i| {
                let x = (i % w) as f32;
                100.0 + 20.0 * (x * 2.0 * std::f32::consts::PI / 16.0).sin()
            })
            .collect();
        let up = redimensionar(&d, w, h, 128, 128);
        let back = redimensionar(&up, 128, 128, w, h);
        let err: f32 =
            d.iter().zip(&back).map(|(a, b)| (a - b).abs()).sum::<f32>() / d.len() as f32;
        assert!(err < 2.0, "error medio {err}");
    }
}
