//! Ataques del benchmark. Existen solo para medir; no se publica un pipeline para quitar marcas
//! (DEC-002). Cada ataque es determinista dada su semilla.

use traze_core::rng::Rng;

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

pub fn aplicar_imagen(_img: &image::RgbImage, _ataque: &Ataque, _rng: &mut Rng) -> image::RgbImage {
    unimplemented!("E3: aplicar ataque a imagen")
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
