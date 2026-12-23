//! FFT compleja 1D y 2D (radix 2 con relleno), escrita a mano. Base de la plantilla de
//! sincronización, la log-polar y la correlación de fase.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Complejo {
    pub re: f32,
    pub im: f32,
}

pub fn fft2d(_datos: &mut [Complejo], _ancho: usize, _alto: usize, _inversa: bool) {
    unimplemented!("E2: FFT 2D")
}
