//! Ataques del benchmark. Existen solo para medir; no se publica un pipeline para quitar marcas
//! (DEC-002). Cada ataque es determinista dada su semilla.

use traze_core::{remuestreo, rng::Rng};

/// Un ataque parametrizado. El nombre y los parámetros salen tal cual en la fila del benchmark.
#[derive(Clone, Debug, PartialEq)]
pub enum Ataque {
    Ninguno,
    /// Fracción del área que se quita (0,10 a 0,50), con posición elegida por la semilla.
    Recorte {
        fraccion: f32,
    },
    /// Factor de escala (0,5 a 2,0) con remuestreo bilineal o bicúbico propio.
    Escala {
        factor: f32,
    },
    Rotacion {
        grados: f32,
    },
    /// Recompresión JPEG con el codificador del crate `image`.
    Jpeg {
        calidad: u8,
    },
    /// Perfil de app de mensajería: reescala al lado máximo y JPEG de calidad media.
    Mensajeria,
    /// Recorta o difumina la marca visible y borra los metadatos.
    QuitarVisibleYMetadatos,
    CapturaPantalla,
    /// Mezcla de k copias (promedio por píxel o por regiones).
    Mezcla {
        copias: usize,
    },
}

impl Ataque {
    pub fn nombre(&self) -> String {
        format!("{self:?}")
    }
}

pub fn aplicar_imagen(img: &image::RgbImage, ataque: &Ataque, rng: &mut Rng) -> image::RgbImage {
    match ataque {
        Ataque::Ninguno => img.clone(),
        Ataque::Recorte { fraccion } => recortar(img, *fraccion, rng),
        Ataque::Escala { factor } => escalar(img, *factor),
        Ataque::Jpeg { calidad } => jpeg(img, *calidad),
        otro => unimplemented!("ataque fuera de H1: {otro:?}"),
    }
}

/// Quita `fraccion` del área conservando la proporción (cada lado se queda con
/// `sqrt(1 - fraccion)`); la posición del rectángulo que queda la elige la semilla.
pub fn recortar(img: &image::RgbImage, fraccion: f32, rng: &mut Rng) -> image::RgbImage {
    let lado = (1.0 - fraccion.clamp(0.0, 0.99)).sqrt();
    let (w, h) = img.dimensions();
    let nw = ((w as f32 * lado).round() as u32).clamp(1, w);
    let nh = ((h as f32 * lado).round() as u32).clamp(1, h);
    let x0 = (rng.siguiente() % (w - nw + 1) as u64) as u32;
    let y0 = (rng.siguiente() % (h - nh + 1) as u64) as u32;
    image::imageops::crop_imm(img, x0, y0, nw, nh).to_image()
}

/// Escala uniforme con el remuestreo propio de `traze-core` (bilineal con antialias al reducir).
pub fn escalar(img: &image::RgbImage, factor: f32) -> image::RgbImage {
    let (w, h) = img.dimensions();
    let nw = ((w as f32 * factor).round() as u32).max(1);
    let nh = ((h as f32 * factor).round() as u32).max(1);
    remuestreo::redimensionar_rgb(img, nw, nh)
}

/// Codifica y decodifica en JPEG con el codificador del crate `image`.
pub fn jpeg(img: &image::RgbImage, calidad: u8) -> image::RgbImage {
    let mut buf = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, calidad.clamp(1, 100))
        .encode_image(img)
        .expect("codificar JPEG en memoria no falla");
    image::load_from_memory_with_format(&buf, image::ImageFormat::Jpeg)
        .expect("el JPEG recién escrito se puede leer")
        .to_rgb8()
}

/// Ataques solo de video (E7).
#[derive(Clone, Debug, PartialEq)]
pub enum AtaqueVideo {
    CuadrosPerdidos { fraccion: f32 },
    CambioRitmo { factor: f32 },
    JpegPorCuadro { calidad: u8 },
    Av1,
    CodecPropio,
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn img() -> image::RgbImage {
        image::RgbImage::from_fn(100, 80, |x, y| {
            image::Rgb([x as u8, y as u8, (x ^ y) as u8])
        })
    }

    #[test]
    fn recorte_quita_el_area_pedida() {
        let mut r = Rng::con_semilla(1);
        for f in [0.1f32, 0.25, 0.5] {
            let c = aplicar_imagen(&img(), &Ataque::Recorte { fraccion: f }, &mut r);
            let area = (c.width() * c.height()) as f32 / 8000.0;
            assert!((area - (1.0 - f)).abs() < 0.03, "{area}");
        }
    }

    #[test]
    fn escala_cambia_tamano() {
        let mut r = Rng::con_semilla(2);
        let c = aplicar_imagen(&img(), &Ataque::Escala { factor: 0.5 }, &mut r);
        assert_eq!(c.dimensions(), (50, 40));
        let c = aplicar_imagen(&img(), &Ataque::Escala { factor: 1.5 }, &mut r);
        assert_eq!(c.dimensions(), (150, 120));
    }

    #[test]
    fn jpeg_degrada_poco_en_calidad_alta() {
        let mut r = Rng::con_semilla(3);
        let o = image::RgbImage::from_fn(64, 64, |x, y| {
            image::Rgb([(x * 4) as u8, (y * 4) as u8, 90])
        });
        let a = aplicar_imagen(&o, &Ataque::Jpeg { calidad: 95 }, &mut r);
        let b = aplicar_imagen(&o, &Ataque::Jpeg { calidad: 50 }, &mut r);
        let err = |x: &image::RgbImage| {
            x.as_raw()
                .iter()
                .zip(o.as_raw())
                .map(|(p, q)| (*p as f32 - *q as f32).abs())
                .sum::<f32>()
        };
        assert!(err(&a) < err(&b));
        assert_eq!(a.dimensions(), o.dimensions());
    }

    #[test]
    fn ninguno_es_identidad() {
        let mut r = Rng::con_semilla(4);
        assert_eq!(aplicar_imagen(&img(), &Ataque::Ninguno, &mut r), img());
    }
}
