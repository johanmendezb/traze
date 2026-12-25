//! Reenvío por una app de mensajería y limpieza de las capas borrables.

use image::RgbImage;
use traze_core::{color, dct, PlanoY};

/// Tabla de cuantización de color del anexo K de JPEG (ITU-T T.81).
const PASOS_COLOR: [u16; 64] = {
    let mut t = [99u16; 64];
    let esquina = [
        [17, 18, 24, 47],
        [18, 21, 26, 66],
        [24, 26, 56, 99],
        [47, 66, 99, 99],
    ];
    let mut i = 0;
    while i < 16 {
        t[i / 4 * 8 + i % 4] = esquina[i / 4][i % 4];
        i += 1;
    }
    t
};

/// Cuantiza un plano de color como JPEG. Es la única pérdida del formato: el resto es exacto.
fn cuantizar_color(p: &mut PlanoY, calidad: u8) {
    let q = calidad.clamp(1, 100) as u32;
    let e = if q < 50 { 5000 / q } else { 200 - 2 * q };
    let pasos = PASOS_COLOR.map(|v| ((v as u32 * e + 50) / 100).clamp(1, 255) as f32);
    let (w, h) = (p.ancho, p.alto);
    for by in (0..h).step_by(8) {
        for bx in (0..w).step_by(8) {
            // El borde se completa repitiendo el último píxel.
            let sitio = |k: usize| (by + k / 8).min(h - 1) * w + (bx + k % 8).min(w - 1);
            let mut c = dct::directa(&std::array::from_fn(|k| p.datos[sitio(k)] - 128.0));
            for (c, q) in c.iter_mut().zip(&pasos) {
                *c = (*c / q).round() * q;
            }
            let b = dct::inversa(&c);
            for y in 0..8.min(h - by) {
                for x in 0..8.min(w - bx) {
                    p.datos[(by + y) * w + bx + x] =
                        (b[y * 8 + x] + 128.0).round().clamp(0.0, 255.0);
                }
            }
        }
    }
}

/// JPEG con submuestreo de color 4:2:0. El codificador del crate `image` solo hace 4:4:4, así que la
/// luminancia pasa por él y el color se reduce a la mitad y se cuantiza aquí.
pub fn jpeg_420(img: &RgbImage, calidad: u8) -> RgbImage {
    let (y, cb, cr) = color::separar(img);
    let (w, h) = (y.ancho, y.alto);
    let gris = image::GrayImage::from_raw(
        w as u32,
        h as u32,
        y.datos.iter().map(|v| v.round() as u8).collect(),
    )
    .expect("un byte por píxel");
    let y = PlanoY {
        ancho: w,
        alto: h,
        datos: crate::recomprimir_gris(&gris, calidad)
            .iter()
            .map(|v| *v as f32)
            .collect(),
    };
    let (mw, mh) = (w.div_ceil(2), h.div_ceil(2));
    let [cb, cr] = [cb, cr].map(|c| {
        let mut m = PlanoY::nuevo(mw, mh);
        for (k, v) in m.datos.iter_mut().enumerate() {
            let (x, y) = (2 * (k % mw), 2 * (k / mw));
            let (x1, y1) = ((x + 1).min(w - 1), (y + 1).min(h - 1));
            *v = (c[y * w + x] + c[y * w + x1] + c[y1 * w + x] + c[y1 * w + x1]) / 4.0;
        }
        cuantizar_color(&mut m, calidad);
        // Al leer, cada muestra de color cubre su cuadrado de 2x2.
        (0..w * h)
            .map(|k| m.datos[k / w / 2 * mw + k % w / 2])
            .collect::<Vec<f32>>()
    });
    color::unir(&y, &cb, &cr)
}

/// Fracción de la altura que ocupa la banda visible simulada. La real llega en H6.
pub const ALTO_DE_BANDA: f32 = 0.08;

pub(crate) fn banda(alto: u32) -> u32 {
    ((alto as f32 * ALTO_DE_BANDA).round() as u32).clamp(1, alto - 1)
}

/// Pone en el borde inferior una banda oscura translúcida con trazos claros del grosor de un texto.
pub fn poner_banda(img: &RgbImage) -> RgbImage {
    let mut o = img.clone();
    let (h, b) = (img.height(), banda(img.height()));
    let g = (b / 8).max(1);
    for y in h - b..h {
        for x in 0..img.width() {
            let (cx, cy) = (x / g, (y - (h - b)) / g);
            // Letras de cinco celdas de ancho con una de separación.
            let trazo = (2..6).contains(&cy) && cx % 6 < 4 && (cx % 6 == 0 || cy == 2 || cy == 4);
            for c in &mut o.get_pixel_mut(x, y).0 {
                *c = if trazo {
                    235
                } else {
                    (*c as u32 * 2 / 5) as u8
                };
            }
        }
    }
    o
}

/// Difumina la banda hasta que el texto no se lee.
pub fn difuminar_banda(img: &RgbImage) -> RgbImage {
    let b = banda(img.height());
    let y0 = img.height() - b;
    let r = (b / 3).max(2) as usize;
    let mut o = img.clone();
    for k in 0..3 {
        let mut p = PlanoY::nuevo(img.width() as usize, b as usize);
        for (i, v) in p.datos.iter_mut().enumerate() {
            let (x, y) = (i as u32 % img.width(), i as u32 / img.width());
            *v = img.get_pixel(x, y0 + y)[k] as f32;
        }
        // Tres medias en caja se parecen a una gaussiana.
        for _ in 0..3 {
            p.datos = traze_core::ciego::media_en_caja(&p.datos, p.ancho, p.alto, r);
        }
        for (i, v) in p.datos.iter().enumerate() {
            let (x, y) = (i as u32 % img.width(), i as u32 / img.width());
            o.get_pixel_mut(x, y0 + y)[k] = v.round() as u8;
        }
    }
    o
}

/// Lo que hace cualquier programa que abre y guarda: quedan los píxeles y se pierden los metadatos.
pub fn sin_metadatos(archivo: &[u8]) -> image::ImageResult<Vec<u8>> {
    let img = image::load_from_memory(archivo)?;
    let mut o = std::io::Cursor::new(Vec::new());
    img.write_to(&mut o, image::ImageFormat::Png)?;
    Ok(o.into_inner())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{aplicar_imagen, Ataque};
    use traze_core::rng::Rng;

    fn img() -> RgbImage {
        RgbImage::from_fn(301, 199, |x, y| {
            image::Rgb([
                (x * 3 / 4) as u8,
                (128 + (x / 9 + y / 7) % 60) as u8,
                (200 - y) as u8,
            ])
        })
    }

    /// La luminancia sale igual que en un JPEG de un solo plano y el color pierde detalle, no el tono.
    #[test]
    fn jpeg_420_conserva_tono_y_luminancia() {
        let o = img();
        let c = jpeg_420(&o, 70);
        assert_eq!(c.dimensions(), o.dimensions());
        let media =
            |i: &RgbImage, k: usize| i.pixels().map(|p| p[k] as f64).sum::<f64>() / (301.0 * 199.0);
        for k in 0..3 {
            assert!((media(&o, k) - media(&c, k)).abs() < 1.5, "canal {k}");
        }
        let p = |c| traze_core::metricas::psnr(&color::luminancia(&o), &color::luminancia(c));
        let entero = crate::jpeg(&o, 70);
        assert!((p(&c) - p(&entero)).abs() < 1.5, "{} {}", p(&c), p(&entero));
    }

    #[test]
    fn mensajeria_solo_reduce_lo_que_pasa_del_lado() {
        let a = |lado| {
            let a = Ataque::Mensajeria { lado, calidad: 70 };
            aplicar_imagen(&img(), &a, &mut Rng::con_semilla(1)).dimensions()
        };
        assert_eq!(a(400), (301, 199));
        assert_eq!(a(150), (150, 99));
    }

    #[test]
    fn la_banda_se_quita_y_lo_demas_no_cambia() {
        let (o, mut r) = (img(), Rng::con_semilla(1));
        let v = poner_banda(&o);
        assert_ne!(v, o);
        let c = aplicar_imagen(&v, &Ataque::QuitarBanda { difuminar: false }, &mut r);
        assert_eq!(c.dimensions(), (301, 199 - banda(199)));
        assert!(c.enumerate_pixels().all(|(x, y, p)| p == o.get_pixel(x, y)));
        // Difuminada, la fila de trazos queda casi lisa.
        let d = aplicar_imagen(&v, &Ataque::QuitarBanda { difuminar: true }, &mut r);
        let salto = |i: &RgbImage| {
            let y = 199 - banda(199) + banda(199) / 2;
            (100..200)
                .map(|x| i.get_pixel(x, y)[0].abs_diff(i.get_pixel(x + 1, y)[0]))
                .max()
        };
        assert!(
            salto(&v) > Some(60) && salto(&d) < Some(12),
            "{:?}",
            salto(&d)
        );
    }

    #[test]
    fn guardar_de_nuevo_borra_los_metadatos() {
        let mut o = std::io::Cursor::new(Vec::new());
        img().write_to(&mut o, image::ImageFormat::Png).unwrap();
        let mut v = o.into_inner();
        // Un bloque tEXt tras la cabecera (8 bytes de firma y 25 de IHDR).
        let datos = b"tEXtComment\0token-37";
        let mut crc = !0u32;
        for b in datos {
            crc ^= *b as u32;
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xEDB8_8320 & (0u32.wrapping_sub(crc & 1)));
            }
        }
        let mut bloque = ((datos.len() - 4) as u32).to_be_bytes().to_vec();
        bloque.extend(datos);
        bloque.extend((!crc).to_be_bytes());
        v.splice(33..33, bloque);
        let tiene = |v: &[u8]| v.windows(8).any(|w| w == b"token-37");
        assert!(tiene(&v));
        let limpio = sin_metadatos(&v).unwrap();
        assert!(!tiene(&limpio));
        assert_eq!(image::load_from_memory(&limpio).unwrap().to_rgb8(), img());
    }
}
