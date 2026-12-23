//! Código corrector de errores escrito a mano para la carga de una sola copia.
//! La decodificación es suave (recibe correlaciones, no bits duros). La elección exacta del código
//! se fija en la E1 y queda en DEC-007.

pub fn codificar(_datos: &[u8]) -> Vec<i8> {
    unimplemented!("E1: codificación")
}

pub fn decodificar_suave(_correlaciones: &[f32]) -> Option<Vec<u8>> {
    unimplemented!("E1: decodificación suave")
}
