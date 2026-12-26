//! Conversión RGB a YCbCr (BT.601 de rango completo) y de vuelta. Solo Y se marca (DEC-004).

use crate::PlanoY;

#[inline]
pub(crate) fn y_de(r: f32, g: f32, b: f32) -> f32 {
    0.299 * r + 0.587 * g + 0.114 * b
}

/// Separa una imagen RGB8 en Y (para marcar) y Cb, Cr (que pasan intactos).
pub fn separar(rgb: &image::RgbImage) -> (PlanoY, Vec<f32>, Vec<f32>) {
    let (w, h) = (rgb.width() as usize, rgb.height() as usize);
    let mut y = PlanoY::nuevo(w, h);
    let mut cb = vec![0f32; w * h];
    let mut cr = vec![0f32; w * h];
    for (i, p) in rgb.pixels().enumerate() {
        let (r, g, b) = (p[0] as f32, p[1] as f32, p[2] as f32);
        y.datos[i] = y_de(r, g, b);
        cb[i] = 128.0 - 0.168_736 * r - 0.331_264 * g + 0.5 * b;
        cr[i] = 128.0 + 0.5 * r - 0.418_688 * g - 0.081_312 * b;
    }
    (y, cb, cr)
}

/// Solo la luminancia, sin reservar Cb y Cr.
pub fn luminancia(rgb: &image::RgbImage) -> PlanoY {
    let (w, h) = (rgb.width() as usize, rgb.height() as usize);
    let mut y = PlanoY::nuevo(w, h);
    for (d, p) in y.datos.iter_mut().zip(rgb.as_raw().as_chunks::<3>().0) {
        *d = y_de(p[0] as f32, p[1] as f32, p[2] as f32);
    }
    y
}

#[inline]
fn a_u8(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

/// Rearma la imagen RGB8 con la Y marcada.
pub fn unir(y: &PlanoY, cb: &[f32], cr: &[f32]) -> image::RgbImage {
    // Sin todos los datos, o con lados que `image` no admite, no hay imagen que armar.
    let lado = |v: usize| u32::try_from(v).is_ok();
    let n = y.ancho.saturating_mul(y.alto);
    if !(y.cabe() && lado(y.ancho) && lado(y.alto) && cb.len() >= n && cr.len() >= n) {
        return image::RgbImage::new(0, 0);
    }
    let mut out = image::RgbImage::new(y.ancho as u32, y.alto as u32);
    for (i, p) in out.pixels_mut().enumerate() {
        let (yy, b, r) = (y.datos[i], cb[i] - 128.0, cr[i] - 128.0);
        p[0] = a_u8(yy + 1.402 * r);
        p[1] = a_u8(yy - 0.344_136 * b - 0.714_136 * r);
        p[2] = a_u8(yy + 1.772 * b);
    }
    out
}

/// Suma `delta_y` a la luminancia sin tocar Cb ni Cr. En BT.601 de rango completo, cambiar solo Y
/// equivale a sumar el mismo valor a R, G y B (las filas de la inversa tienen coeficiente 1 en Y),
/// así que no hace falta pasar por YCbCr completo.
pub fn sumar_a_luminancia(rgb: &image::RgbImage, delta_y: &PlanoY) -> image::RgbImage {
    let mut out = rgb.clone();
    for (p, d) in out
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(delta_y.datos.iter())
    {
        for c in p.iter_mut() {
            *c = a_u8(*c as f32 + d);
        }
    }
    out
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{propiedad, prueba::exigir, rng::Rng};

    #[test]
    fn ida_y_vuelta_propiedad() {
        propiedad!("color ida y vuelta", 10_000, |g| g.bytes(3), |p: &Vec<
            u8,
        >| {
            let Ok(p) = <[u8; 3]>::try_from(p.as_slice()) else {
                return Ok(());
            };
            let (y, cb, cr) = separar(&image::RgbImage::from_pixel(1, 1, image::Rgb(p)));
            let v = unir(&y, &cb, &cr).into_raw();
            exigir(
                p.iter().zip(&v).all(|(a, b)| a.abs_diff(*b) <= 1),
                &format!("{p:?} vuelve como {v:?}"),
            )
        });
    }

    #[test]
    fn extremos_saturan_sin_desborde() {
        for c in [0u8, 255] {
            let img = image::RgbImage::from_pixel(2, 2, image::Rgb([c; 3]));
            for d in [-300f32, 300.0] {
                let mut p = PlanoY::nuevo(2, 2);
                p.datos.fill(d);
                let r = sumar_a_luminancia(&img, &p);
                assert!(r.iter().all(|v| *v == if d < 0.0 { 0 } else { 255 }));
            }
        }
    }

    #[test]
    fn sumar_luminancia_equivale_a_unir() {
        let mut r = Rng::con_semilla(5);
        let mut img = image::RgbImage::new(16, 16);
        for p in img.pixels_mut() {
            for c in 0..3 {
                p[c] = 20 + (r.siguiente() % 200) as u8;
            }
        }
        let (mut y, cb, cr) = separar(&img);
        let mut d = PlanoY::nuevo(16, 16);
        for v in d.datos.iter_mut() {
            *v = (r.uniforme() as f32 - 0.5) * 6.0;
        }
        for (a, b) in y.datos.iter_mut().zip(&d.datos) {
            *a += b;
        }
        let a = unir(&y, &cb, &cr);
        let b = sumar_a_luminancia(&img, &d);
        for (x, z) in a.as_raw().iter().zip(b.as_raw()) {
            assert!((*x as i32 - *z as i32).abs() <= 1);
        }
    }

    #[test]
    fn luminancia_igual_a_separar() {
        let img = image::RgbImage::from_pixel(4, 4, image::Rgb([10, 200, 77]));
        let (y, _, _) = separar(&img);
        assert_eq!(y, luminancia(&img));
    }
}
