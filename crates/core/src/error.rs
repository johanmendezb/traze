use std::fmt;

#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// Función del esqueleto que aún no tiene lógica (épica pendiente).
    NoImplementado(&'static str),
    FormatoInvalido(String),
    Dimensiones(String),
    /// Versión del algoritmo que este detector no conoce (DEC-015).
    VersionDesconocida(u16),
    /// Archivo bien formado de una variante que no se admite (10 bits, 4:2:2, entrelazado).
    NoSoportado(String),
    /// La entrada supera los límites de DEC-024.
    Limite(String),
    Imagen(image::ImageError),
    Es(std::io::Error),
}

pub type Resultado<T> = Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoImplementado(que) => write!(f, "aún no implementado: {que}"),
            Error::FormatoInvalido(m) => write!(f, "formato inválido: {m}"),
            Error::Dimensiones(m) => write!(f, "dimensiones inválidas: {m}"),
            Error::VersionDesconocida(n) => write!(f, "versión de algoritmo desconocida: {n}"),
            Error::NoSoportado(m) => write!(f, "formato no admitido: {m}"),
            Error::Limite(m) => write!(f, "entrada fuera de límites: {m}"),
            Error::Imagen(e) => write!(f, "imagen: {e}"),
            Error::Es(e) => write!(f, "entrada o salida: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<image::ImageError> for Error {
    fn from(e: image::ImageError) -> Self {
        match e {
            image::ImageError::Limits(_) => {
                Error::Limite("la imagen pide más memoria de la permitida".into())
            }
            e => Error::Imagen(e),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Es(e)
    }
}
