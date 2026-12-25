//! Núcleo de Traze.
//!
//! Librería pura: marca cada copia con una huella por comprador y, ante una copia filtrada,
//! devuelve el token opaco del comprador con su nivel de confianza. Ni la CLI ni el servicio HTTP
//! contienen lógica de marca: solo llaman a este crate.
//!
//! Marcar y detectar imágenes funciona con el original (modo informado) y sin él (modo ciego). Tardos,
//! video y el servicio llegan por épicas (ver `docs/BACKLOG.md`).
#![allow(clippy::needless_range_loop)]

pub mod acusar;
pub mod afin;
pub mod capas;
pub mod carga;
pub mod ciego;
pub mod color;
pub mod dct;
pub mod ecc;
pub mod entrada;
pub mod error;
pub mod espectro;
pub mod fft;
pub mod imagen;
pub mod llaves;
pub mod logpolar;
pub mod mascara;
pub mod mate;
pub mod metricas;
pub mod plantilla;
pub mod proyectiva;
#[cfg(any(test, feature = "arnes"))]
pub mod prueba;
pub mod registro;
pub mod remuestreo;
pub mod rng;
pub mod sha256;
pub mod video;

pub use carga::{IdContenido, IdLlave, VersionAlgoritmo};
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

    /// Copia el rectángulo `ancho x alto` con esquina en `(x0, y0)`.
    pub fn recorte(&self, x0: usize, y0: usize, ancho: usize, alto: usize) -> Self {
        assert!(x0 + ancho <= self.ancho && y0 + alto <= self.alto);
        let mut datos = Vec::with_capacity(ancho * alto);
        for y in y0..y0 + alto {
            datos.extend_from_slice(&self.datos[y * self.ancho + x0..][..ancho]);
        }
        Self { ancho, alto, datos }
    }
}

/// Modo de detección.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    /// Sin original: se realinea con la plantilla de Fourier y el mosaico.
    Ciego,
    /// Con el original que guarda la plataforma: registro contra el original.
    Informado,
}

/// Resultado de detectar sobre una copia sospechosa.
#[derive(Clone, Debug)]
pub struct Deteccion {
    /// Compradores acusados, de mayor a menor puntaje. Vacío si nadie llega al umbral ("sin
    /// marca").
    pub acusados: Vec<Acusado>,
    /// Puntaje más alto observado, acuse o no.
    pub puntaje_maximo: f64,
    /// Umbral aplicado, ya corregido por el número de hipótesis.
    pub umbral: f64,
    /// Parte del original que cubre la copia, según el mejor registro contra el original.
    pub alineacion: Option<registro::Geometria>,
    /// Transformación del original a la copia en la mejor hipótesis. En el modo ciego va en unidades de
    /// la huella (`VersionAlgoritmo::celda` píxeles del original cada una) y la posición se conoce módulo
    /// un mosaico (256 unidades).
    pub transformacion: Option<proyectiva::Proyectiva>,
    /// Punto de la copia alrededor del que se halló la transformación sin el original.
    pub(crate) foco: Option<(f64, f64)>,
    /// Puntaje de cada índice de comprador en la mejor hipótesis, antes de buscar más coludidos. Vacío
    /// si no se pudo comparar nada.
    pub puntajes: Vec<f64>,
    /// Mezcla de tres o más copias de un formato anterior a Tardos: hay huella, pero acusar podría
    /// señalar a un inocente, y `acusados` queda vacío (ver `ecc::mezcla_ambigua`).
    pub mezcla_ambigua: bool,
}

#[derive(Clone, Debug)]
pub struct Acusado {
    pub token: TokenComprador,
    pub puntaje_sigma: f64,
    /// Cota de la probabilidad de que una copia sin huella llegue a este puntaje.
    pub prob_falsa: f64,
    pub version: VersionAlgoritmo,
    pub id_llave: IdLlave,
    /// Archivo al que corresponde la copia, entre los candidatos.
    pub contenido: IdContenido,
}
