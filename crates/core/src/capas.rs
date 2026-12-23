//! Tres capas en una pasada: visible (disuade), invisible (prueba) y metadatos (barata).
//! Solo la invisible es investigación; las otras dos se asumen borrables.
//!
//! H1 escribe solo la capa invisible: `texto_visible` y `con_metadatos` se ignoran hasta H6.

use crate::{color, ecc, espectro, llaves::LlaveCliente, Resultado, TokenComprador};

#[derive(Clone, Debug)]
pub struct PedidoMarca {
    pub token: TokenComprador,
    /// Texto de la marca visible (por ejemplo, el usuario del comprador). `None` la omite.
    pub texto_visible: Option<String>,
    pub con_metadatos: bool,
}

/// Carga de H1: el token es el índice del comprador en el archivo (0 a 1023), que la plataforma
/// traduce a su comprador real. Con Tardos (H3) el token pasará a elegir una palabra de código.
pub fn indice_de_token(t: &TokenComprador) -> Resultado<u16> {
    t.0.trim()
        .parse::<u16>()
        .ok()
        .filter(|v| (*v as usize) < (1 << ecc::BITS_DATOS))
        .ok_or_else(|| {
            crate::Error::FormatoInvalido(format!(
                "en H1 el token debe ser un índice de comprador entre 0 y {}",
                (1 << ecc::BITS_DATOS) - 1
            ))
        })
}

/// Escribe las capas sobre una imagen en una sola pasada (en H1, solo la invisible).
pub fn marcar_imagen(
    img: &image::DynamicImage,
    pedido: &PedidoMarca,
    llave: &LlaveCliente,
) -> Resultado<image::DynamicImage> {
    let id = indice_de_token(&pedido.token)?;
    let rgb = img.to_rgb8();
    if rgb.width() < 8 || rgb.height() < 8 {
        return Err(crate::Error::Dimensiones(
            "la imagen debe medir al menos 8x8".into(),
        ));
    }
    Ok(image::DynamicImage::ImageRgb8(marcar_rgb(&rgb, id, llave)))
}

/// Núcleo del embebido sobre RGB8, sin conversiones de formato.
pub fn marcar_rgb(rgb: &image::RgbImage, id: u16, llave: &LlaveCliente) -> image::RgbImage {
    let bits = ecc::codificar_valor(id);
    let y = color::luminancia(rgb);
    let d = espectro::senal(&y, &bits, llave, 1.0);
    color::sumar_a_luminancia(rgb, &d)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn token_valido_e_invalido() {
        assert_eq!(indice_de_token(&TokenComprador("37".into())).unwrap(), 37);
        assert!(indice_de_token(&TokenComprador("1024".into())).is_err());
        assert!(indice_de_token(&TokenComprador("abc".into())).is_err());
    }

    #[test]
    fn marcar_cambia_poco() {
        let img = image::RgbImage::from_fn(64, 64, |x, y| {
            image::Rgb([(x * 3) as u8, (y * 3) as u8, ((x + y) * 2) as u8])
        });
        let llave = LlaveCliente::desde_bytes([7; 32]);
        let m = marcar_rgb(&img, 5, &llave);
        let p = crate::metricas::psnr(&color::luminancia(&img), &color::luminancia(&m));
        assert!(p > 38.0, "{p}");
        assert_ne!(img, m);
    }
}
