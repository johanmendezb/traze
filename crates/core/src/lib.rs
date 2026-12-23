//! Núcleo de Traze.
#![allow(clippy::needless_range_loop)]
//!
//! Librería pura: marca cada copia con una huella por comprador y, ante una copia filtrada,
//! devuelve el token opaco del comprador con su nivel de confianza. Ni la CLI ni el servicio HTTP
//! contienen lógica de marca: solo llaman a este crate.
//!
//! Desde H1: color, DCT, máscara, espectro ensanchado, código corrector, registro informado y
//! métricas tienen lógica; el resto de los tipos y firmas llega por épicas
//! (ver `docs/BACKLOG.md`).

pub mod acusar;
pub mod capas;
pub mod color;
pub mod dct;
pub mod ecc;
pub mod error;
pub mod espectro;
pub mod fft;
pub mod imagen;
pub mod llaves;
pub mod logpolar;
pub mod mascara;
pub mod metricas;
pub mod plantilla;
pub mod registro;
pub mod remuestreo;
pub mod rng;
pub mod video;

pub use error::{Error, Resultado};
pub use llaves::{LlaveCliente, TokenComprador};

/// Plano de luminancia (Y) en coma flotante, fila por fila. Es la única señal que se marca.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanoY {
    pub ancho: usize,
    pub alto: usize,
    pub datos: Vec<f32>,
}

impl PlanoY {
    pub fn nuevo(ancho: usize, alto: usize) -> Self {
        Self {
            ancho,
            alto,
            datos: vec![0.0; ancho * alto],
        }
    }
}

/// Modo de detección.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    /// Sin original: se realinea con la plantilla de Fourier y el mosaico.
    Ciego,
    /// Con el original que guarda la plataforma: registro por correlación de fase.
    Informado,
}

/// Resultado de detectar sobre una copia sospechosa.
#[derive(Clone, Debug)]
pub struct Deteccion {
    /// Compradores acusados, de mayor a menor puntaje. Vacío si nadie supera el umbral.
    pub acusados: Vec<Acusado>,
    /// Puntaje máximo en desviaciones estándar sobre la distribución de inocentes.
    pub margen_sigma: f64,
}

#[derive(Clone, Debug)]
pub struct Acusado {
    pub token: TokenComprador,
    pub puntaje_sigma: f64,
}
