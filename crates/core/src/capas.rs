//! Tres capas en una pasada: visible (disuade), invisible (prueba) y metadatos (barata).
//! Solo la invisible es investigación; las otras dos se asumen borrables.

use crate::{llaves::LlaveCliente, Resultado, TokenComprador};

#[derive(Clone, Debug)]
pub struct PedidoMarca {
    pub token: TokenComprador,
    /// Texto de la marca visible (por ejemplo, el usuario del comprador). `None` la omite.
    pub texto_visible: Option<String>,
    pub con_metadatos: bool,
}

/// Escribe las tres capas sobre una imagen en una sola pasada.
pub fn marcar_imagen(
    _img: &image::DynamicImage,
    _pedido: &PedidoMarca,
    _llave: &LlaveCliente,
) -> Resultado<image::DynamicImage> {
    Err(crate::Error::NoImplementado(
        "E1: marcar imagen en tres capas",
    ))
}
