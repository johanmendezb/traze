//! De bytes a bytes: decodificar, marcar las tres capas y volver a codificar. La CLI y el servicio pasan
//! por aquí, y por eso dan los mismos bytes con la misma entrada (DEC-012).

use std::time::{Duration, Instant};

use crate::{
    capas::{self, PedidoMarca},
    carga::VersionAlgoritmo,
    entrada::{decodificar, Limites},
    imagen,
    metadatos::{self, Metadato},
    visible::Posicion,
    Deteccion, Error, IdContenido, LlaveCliente, Modo, Resultado, TokenComprador,
};

/// Calidad alta: la copia entregada no debería gastar margen de la huella.
const CALIDAD_JPEG: u8 = 95;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Formato {
    Png,
    Jpeg,
    /// Sin pérdida.
    Webp,
}

impl Formato {
    pub fn de_bytes(b: &[u8]) -> Resultado<Self> {
        match image::guess_format(b) {
            Ok(image::ImageFormat::Png) => Ok(Self::Png),
            Ok(image::ImageFormat::Jpeg) => Ok(Self::Jpeg),
            Ok(image::ImageFormat::WebP) => Ok(Self::Webp),
            _ => Err(Error::NoSoportado("solo PNG, JPEG y WebP".into())),
        }
    }

    /// Por nombre o extensión: `png`, `jpg`, `jpeg` o `webp`.
    pub fn de_nombre(n: &str) -> Resultado<Self> {
        match n.to_ascii_lowercase().as_str() {
            "png" => Ok(Self::Png),
            "jpg" | "jpeg" => Ok(Self::Jpeg),
            "webp" => Ok(Self::Webp),
            _ => Err(Error::NoSoportado(
                "la salida debe ser png, jpg, jpeg o webp".into(),
            )),
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpeg",
            Self::Webp => "webp",
        }
    }

    pub fn tipo_mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
        }
    }
}

pub fn codificar(img: &image::DynamicImage, f: Formato) -> Resultado<Vec<u8>> {
    let mut v = std::io::Cursor::new(Vec::new());
    match f {
        Formato::Png => img.write_to(&mut v, image::ImageFormat::Png)?,
        Formato::Webp => img.write_to(&mut v, image::ImageFormat::WebP)?,
        Formato::Jpeg => image::codecs::jpeg::JpegEncoder::new_with_quality(&mut v, CALIDAD_JPEG)
            .encode_image(&img.to_rgb8())?,
    }
    Ok(v.into_inner())
}

/// Qué capas escribir y para quién.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct PedidoArchivo {
    pub token: TokenComprador,
    /// Texto de la capa visible. `None` la omite.
    pub visible: Option<String>,
    pub posicion: Posicion,
    /// Sin ella la copia no se puede rastrear.
    pub invisible: bool,
    pub metadatos: bool,
    /// Formato de salida. `None` conserva el de la entrada.
    pub formato: Option<Formato>,
}

impl PedidoArchivo {
    /// Solo la capa invisible, en el formato de la entrada.
    pub fn nuevo(token: TokenComprador) -> Self {
        Self {
            token,
            visible: None,
            posicion: Posicion::default(),
            invisible: true,
            metadatos: false,
            formato: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ArchivoMarcado {
    pub bytes: Vec<u8>,
    pub formato: Formato,
    /// Hace falta para detectar sin el original.
    pub contenido: IdContenido,
}

/// Marca una imagen completa. El orden es visible, invisible y metadatos: la máscara de la huella se
/// calcula con el texto ya puesto.
pub fn marcar(
    entrada: &[u8],
    pedido: &PedidoArchivo,
    llave: &LlaveCliente,
    limites: &Limites,
) -> Resultado<ArchivoMarcado> {
    let indice = capas::indice_de_token(&pedido.token)?;
    if pedido.visible.is_none() && !pedido.invisible && !pedido.metadatos {
        return Err(Error::FormatoInvalido("pide al menos una capa".into()));
    }
    let img = decodificar(entrada, limites)?;
    let formato = match pedido.formato {
        Some(f) => f,
        None => Formato::de_bytes(entrada)?,
    };
    if pedido.metadatos && formato == Formato::Webp {
        return Err(Error::NoSoportado(
            "los metadatos solo se escriben en PNG y JPEG".into(),
        ));
    }
    let contenido = IdContenido::de_bytes(entrada);
    let img = capas::marcar_capas(
        &img,
        &PedidoMarca {
            token: pedido.token.clone(),
            contenido,
            texto_visible: pedido.visible.clone(),
            con_metadatos: pedido.metadatos,
        },
        pedido.posicion,
        pedido.invisible,
        llave,
    )?;
    let mut bytes = codificar(&img, formato)?;
    if pedido.metadatos {
        let m = Metadato {
            version: VersionAlgoritmo::ACTUAL.numero(),
            id_llave: llave.id(),
            referencia: llave.referencia(&contenido, indice),
        };
        bytes = metadatos::escribir(&bytes, &m)?;
    }
    Ok(ArchivoMarcado {
        bytes,
        formato,
        contenido,
    })
}

/// Contra qué se compara la copia.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum Referencia<'a> {
    /// Los bytes del original que se marcó.
    Original(&'a [u8]),
    /// Identificadores de contenido candidatos.
    Contenidos(&'a [IdContenido]),
}

/// Tiempo de cada etapa de una detección, para los registros de operación.
#[derive(Clone, Copy, Debug, Default)]
#[non_exhaustive]
pub struct Tiempos {
    /// Pasar de bytes a píxeles, de la copia y del original.
    pub decodificar: Duration,
    /// Buscar dónde y cómo cae la copia: registro contra el original y geometría por la plantilla.
    pub alinear: Duration,
    /// El resto: preparar las tablas, correlacionar y puntuar.
    pub detectar: Duration,
}

/// Detecta sobre los bytes de una copia. No mira los metadatos ni la capa visible: no son prueba.
pub fn detectar(
    copia: &[u8],
    referencia: Referencia,
    llaves: &[LlaveCliente],
    limites: &Limites,
) -> Resultado<Deteccion> {
    detectar_con_tiempos(copia, referencia, llaves, limites).map(|(d, _)| d)
}

/// [`detectar`] y además cuánto tardó cada etapa.
pub fn detectar_con_tiempos(
    copia: &[u8],
    referencia: Referencia,
    llaves: &[LlaveCliente],
    limites: &Limites,
) -> Resultado<(Deteccion, Tiempos)> {
    let inicio = Instant::now();
    let s = decodificar(copia, limites)?;
    let original = match referencia {
        Referencia::Original(o) => Some((decodificar(o, limites)?, IdContenido::de_bytes(o))),
        Referencia::Contenidos(_) => None,
    };
    let decodificado = inicio.elapsed();
    crate::tiempos::tomar_alineacion();
    let d = match (referencia, original) {
        (_, Some((o, c))) => imagen::detectar(&s, Some(&o), Modo::Informado, &[c], llaves),
        (Referencia::Contenidos(c), None) => imagen::detectar(&s, None, Modo::Ciego, c, llaves),
        (Referencia::Original(_), None) => unreachable!("el original se decodificó arriba"),
    }?;
    let alinear = crate::tiempos::tomar_alineacion();
    let tiempos = Tiempos {
        decodificar: decodificado,
        alinear,
        detectar: inicio.elapsed().saturating_sub(decodificado + alinear),
    };
    Ok((d, tiempos))
}

/// Comprador al que corresponde la referencia de un metadato. Es una pista y no una prueba: quien tiene
/// el archivo puede copiar la referencia a otro.
pub fn comprador_de(
    m: &Metadato,
    contenido: &IdContenido,
    llave: &LlaveCliente,
) -> Option<TokenComprador> {
    (0..1u16 << crate::ecc::BITS_DATOS)
        .find(|i| llave.referencia(contenido, *i) == m.referencia)
        .map(|i| TokenComprador(i.to_string()))
}
