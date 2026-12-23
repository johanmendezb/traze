//! Modo informado: registro de la copia contra el original por correlación de fase.

use crate::{plantilla::Geometria, PlanoY};

pub fn registrar(_sospechosa: &PlanoY, _original: &PlanoY) -> Option<Geometria> {
    unimplemented!("E1: registro por correlación de fase")
}

/// Deshace la geometría estimada para volver a la rejilla del original.
pub fn realinear(_y: &PlanoY, _g: Geometria, _ancho: usize, _alto: usize) -> PlanoY {
    unimplemented!("E1: realineación")
}
