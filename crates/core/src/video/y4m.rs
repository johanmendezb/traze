//! Lector y escritor Y4M (YUV4MPEG2) escrito a mano. Primero 4:2:0 de 8 bits.

use crate::{PlanoY, Resultado};

#[derive(Clone, Debug, PartialEq)]
pub struct Cabecera {
    pub ancho: usize,
    pub alto: usize,
    pub fps_num: u32,
    pub fps_den: u32,
}

pub struct Cuadro {
    pub y: PlanoY,
    pub u: Vec<u8>,
    pub v: Vec<u8>,
}

pub fn leer(_bytes: &[u8]) -> Resultado<(Cabecera, Vec<Cuadro>)> {
    Err(crate::Error::NoImplementado("E7: leer Y4M"))
}

pub fn escribir(_cab: &Cabecera, _cuadros: &[Cuadro]) -> Vec<u8> {
    unimplemented!("E7: escribir Y4M")
}
