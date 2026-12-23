//! Medios sintéticos para pruebas y benchmark (DEC-003). Todo sale de una semilla: degradados,
//! ruido con espectro 1/f, figuras con bordes, texturas finas y zonas planas, para cubrir los
//! casos donde la máscara perceptual sube o baja la fuerza.

use traze_core::rng::Rng;

/// Tipos de escena sintética. Cada uno estresa una parte distinta del embebedor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Escena {
    Degradado,
    Ruido1f,
    Figuras,
    Textura,
    Plana,
    Mezcla,
}

pub fn imagen(_escena: Escena, _ancho: u32, _alto: u32, _rng: &mut Rng) -> image::RgbImage {
    unimplemented!("E1: generador de imágenes sintéticas")
}

/// Secuencia de cuadros con movimiento sintético (paneo, objetos que se mueven, cortes).
pub fn video(_ancho: u32, _alto: u32, _cuadros: usize, _rng: &mut Rng) -> Vec<image::RgbImage> {
    unimplemented!("E7: generador de video sintético")
}
