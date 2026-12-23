//! Conversión RGB a YCbCr (BT.601 de rango completo) y de vuelta. Solo Y se marca (DEC-004).

use crate::PlanoY;

/// Separa una imagen RGB8 en Y (para marcar) y Cb, Cr (que pasan intactos).
pub fn separar(_rgb: &image::RgbImage) -> (PlanoY, Vec<f32>, Vec<f32>) {
    unimplemented!("E1: RGB a YCbCr")
}

/// Rearma la imagen RGB8 con la Y marcada.
pub fn unir(_y: &PlanoY, _cb: &[f32], _cr: &[f32]) -> image::RgbImage {
    unimplemented!("E1: YCbCr a RGB")
}
