use std::fmt;

#[derive(Debug)]
pub enum Error {
    /// Función del esqueleto que aún no tiene lógica (épica pendiente).
    NoImplementado(&'static str),
    FormatoInvalido(String),
    Dimensiones(String),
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
            Error::Imagen(e) => write!(f, "imagen: {e}"),
            Error::Es(e) => write!(f, "entrada o salida: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<image::ImageError> for Error {
    fn from(e: image::ImageError) -> Self {
        Error::Imagen(e)
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Es(e)
    }
}
