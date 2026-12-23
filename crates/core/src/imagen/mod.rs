//! API de alto nivel para imágenes (JPEG, PNG y WebP con el crate `image`).

use crate::{llaves::LlaveCliente, Deteccion, Modo, Resultado};

pub fn detectar(
    _sospechosa: &image::DynamicImage,
    _original: Option<&image::DynamicImage>,
    _modo: Modo,
    _llave: &LlaveCliente,
) -> Resultado<Deteccion> {
    Err(crate::Error::NoImplementado("E2: detectar en imagen"))
}
