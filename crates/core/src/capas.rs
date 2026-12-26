//! Tres capas en una pasada: visible (disuade), invisible (prueba) y metadatos (barata).
//! Solo la invisible es investigación; las otras dos se asumen borrables.
//!
//! Los metadatos viven en el archivo y no en los píxeles, así que los escribe [`crate::archivo`].

use crate::{
    acusar,
    carga::{IdContenido, VersionAlgoritmo},
    color, ecc,
    espectro::{self, Ensanchado},
    llaves::LlaveCliente,
    visible::{self, Posicion},
    Resultado, TokenComprador,
};

#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct PedidoMarca {
    pub token: TokenComprador,
    /// Identificador del archivo original. La detección necesita el mismo.
    pub contenido: IdContenido,
    /// Texto de la marca visible (por ejemplo, el usuario del comprador). `None` la omite.
    pub texto_visible: Option<String>,
    /// Aquí no tiene efecto: ver [`crate::archivo::marcar`].
    pub con_metadatos: bool,
}

impl PedidoMarca {
    /// Sin texto visible ni metadatos. Existe porque la estructura es `#[non_exhaustive]` y desde otro
    /// crate no se puede escribir campo por campo.
    pub fn nuevo(token: TokenComprador, contenido: IdContenido) -> Self {
        Self {
            token,
            contenido,
            texto_visible: None,
            con_metadatos: false,
        }
    }
}

/// El token es el índice del comprador en el archivo (0 a 1023), que la plataforma
/// traduce a su comprador real. El índice elige la palabra de código.
pub fn indice_de_token(t: &TokenComprador) -> Resultado<u16> {
    t.0.trim()
        .parse::<u16>()
        .ok()
        .filter(|v| (*v as usize) < (1 << ecc::BITS_DATOS))
        .ok_or_else(|| {
            crate::Error::FormatoInvalido(format!(
                "el token debe ser un índice de comprador entre 0 y {}",
                (1 << ecc::BITS_DATOS) - 1
            ))
        })
}

/// Escribe la capa visible, si se pide, y la invisible.
pub fn marcar_imagen(
    img: &image::DynamicImage,
    pedido: &PedidoMarca,
    llave: &LlaveCliente,
) -> Resultado<image::DynamicImage> {
    marcar_capas(img, pedido, Posicion::default(), true, llave)
}

/// Las capas que van en los píxeles, en orden: el texto va primero para que la máscara de la huella lo
/// tenga en cuenta.
pub(crate) fn marcar_capas(
    img: &image::DynamicImage,
    pedido: &PedidoMarca,
    posicion: Posicion,
    invisible: bool,
    llave: &LlaveCliente,
) -> Resultado<image::DynamicImage> {
    let id = indice_de_token(&pedido.token)?;
    if img.width() < 8 || img.height() < 8 {
        return Err(crate::Error::Dimensiones(
            "la imagen debe medir al menos 8x8".into(),
        ));
    }
    let mut marcada = img.to_rgb8();
    if let Some(t) = &pedido.texto_visible {
        visible::escribir(&mut marcada, t, posicion)?;
    }
    if invisible {
        marcada = marcar_rgb(&marcada, id, llave, &pedido.contenido);
    }
    if !img.color().has_alpha() {
        return Ok(image::DynamicImage::ImageRgb8(marcada));
    }
    // El canal alfa pasa intacto.
    let mut rgba = img.to_rgba8();
    for (p, m) in rgba.pixels_mut().zip(marcada.pixels()) {
        p.0[..3].copy_from_slice(&m.0);
    }
    Ok(image::DynamicImage::ImageRgba8(rgba))
}

/// Núcleo del embebido sobre RGB8, sin conversiones de formato. Siempre usa la versión actual del
/// algoritmo (DEC-015).
pub fn marcar_rgb(
    rgb: &image::RgbImage,
    id: u16,
    llave: &LlaveCliente,
    contenido: &IdContenido,
) -> image::RgbImage {
    marcar_con_version(rgb, id, llave, contenido, VersionAlgoritmo::ACTUAL)
}

/// Marca con una versión concreta. Las anteriores solo sirven para las pruebas.
pub fn marcar_con_version(
    rgb: &image::RgbImage,
    id: u16,
    llave: &LlaveCliente,
    contenido: &IdContenido,
    version: VersionAlgoritmo,
) -> image::RgbImage {
    let bits = acusar::palabra_de(version, llave, contenido, id);
    let ens = Ensanchado::de_llave(version, llave, contenido);
    let y = color::luminancia(rgb);
    let d = espectro::senal_con_celda(&y, &bits, &ens, version.celda(y.ancho, y.alto));
    color::sumar_a_luminancia(rgb, &d)
}

/// Escribe solo la plantilla de sincronización, sin carga. El benchmark la usa para comprobar que
/// un archivo sin comprador no acusa a nadie aunque la geometría se encuentre.
pub fn solo_plantilla(rgb: &image::RgbImage, llave: &LlaveCliente) -> image::RgbImage {
    let v = VersionAlgoritmo::ACTUAL;
    let ens = Ensanchado::de_llave(v, llave, &IdContenido([0; 32]));
    let y = color::luminancia(rgb);
    let d = espectro::senal_con_celda(&y, &[0i8; acusar::LONGITUD], &ens, v.celda(y.ancho, y.alto));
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
        let m = marcar_rgb(&img, 5, &llave, &IdContenido([0; 32]));
        let p = crate::metricas::psnr(&color::luminancia(&img), &color::luminancia(&m));
        assert!(p > 38.0, "{p}");
        assert_ne!(img, m);
    }

    #[test]
    fn alfa_intacto_y_bordes_no_multiplos_de_8() {
        let img = image::RgbaImage::from_fn(101, 77, |x, y| {
            image::Rgba([x as u8, y as u8, 90, (x * y) as u8])
        });
        let pedido = PedidoMarca {
            token: TokenComprador("9".into()),
            contenido: IdContenido([0; 32]),
            texto_visible: None,
            con_metadatos: false,
        };
        let llave = LlaveCliente::desde_bytes([7; 32]);
        let m = marcar_imagen(
            &image::DynamicImage::ImageRgba8(img.clone()),
            &pedido,
            &llave,
        )
        .unwrap()
        .to_rgba8();
        assert_eq!(m.dimensions(), (101, 77));
        assert!(m.pixels().zip(img.pixels()).all(|(a, b)| a[3] == b[3]));
        assert!(m.pixels().zip(img.pixels()).any(|(a, b)| a != b));
    }
}
