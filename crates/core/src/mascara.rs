//! Máscara perceptual por bloque: cuánto puede subir la amplitud sin verse (textura y luminancia).

use crate::dct::Bloque;

/// Factor de ganancia por coeficiente para un bloque DCT.
pub fn ganancias(_coeficientes: &Bloque) -> Bloque {
    unimplemented!("E1: máscara perceptual")
}
