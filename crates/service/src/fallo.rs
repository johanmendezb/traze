//! Errores con cuerpo JSON estable. El código es parte del contrato; el mensaje puede cambiar.

use std::time::Duration;

use axum::{
    body::Body,
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use traze_core::{json::cadena, Error};

#[derive(Debug)]
pub struct Fallo {
    pub estado: StatusCode,
    pub codigo: &'static str,
    mensaje: String,
    /// Segundos para la cabecera `retry-after`.
    reintentar: Option<u64>,
}

impl Fallo {
    pub fn nuevo(estado: StatusCode, codigo: &'static str, mensaje: impl Into<String>) -> Self {
        Self {
            estado,
            codigo,
            mensaje: mensaje.into(),
            reintentar: None,
        }
    }

    pub fn pedido(mensaje: impl Into<String>) -> Self {
        Self::nuevo(StatusCode::BAD_REQUEST, "pedido_invalido", mensaje)
    }

    pub fn interno() -> Self {
        let m = "Algo falló de nuestro lado.";
        Self::nuevo(StatusCode::INTERNAL_SERVER_ERROR, "error_interno", m)
    }

    pub fn reintentar_en(mut self, d: Duration) -> Self {
        self.reintentar = Some(d.as_secs() + 1);
        self
    }
}

impl From<Error> for Fallo {
    /// Los mensajes del decodificador no salen: pueden traer detalles internos.
    fn from(e: Error) -> Self {
        match e {
            Error::Limite(m) => Self::nuevo(StatusCode::PAYLOAD_TOO_LARGE, "fuera_de_limites", m),
            Error::FormatoInvalido(m) | Error::Dimensiones(m) => Self::pedido(m),
            Error::NoSoportado(m) => {
                Self::nuevo(StatusCode::UNSUPPORTED_MEDIA_TYPE, "formato_no_admitido", m)
            }
            Error::Imagen(_) | Error::Es(_) => Self::nuevo(
                StatusCode::BAD_REQUEST,
                "imagen_invalida",
                "No se pudo leer la imagen.",
            ),
            Error::NoImplementado(_) | Error::VersionDesconocida(_) => Self::interno(),
            // `Error` es `#[non_exhaustive]`: una variante nueva responde sin detalles hasta que se clasifique.
            _ => Self::interno(),
        }
    }
}

impl IntoResponse for Fallo {
    fn into_response(self) -> Response {
        let cuerpo = format!(
            "{{\"error\":{{\"codigo\":{},\"mensaje\":{}}}}}\n",
            cadena(self.codigo),
            cadena(&self.mensaje)
        );
        let mut r = Response::new(Body::from(cuerpo));
        *r.status_mut() = self.estado;
        let h = r.headers_mut();
        h.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
        if self.estado == StatusCode::UNAUTHORIZED {
            h.insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        }
        if let Some(s) = self.reintentar {
            h.insert(header::RETRY_AFTER, HeaderValue::from(s));
        }
        r
    }
}
