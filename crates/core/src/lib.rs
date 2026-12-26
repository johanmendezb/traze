//! Núcleo de Traze.
//!
//! Librería pura: marca cada copia con una huella por comprador y, ante una copia filtrada,
//! devuelve el token opaco del comprador con su nivel de confianza. Ni la CLI ni el servicio HTTP
//! contienen lógica de marca: solo llaman a este crate.
//!
//! Marcar y detectar funciona con el original (modo informado) y sin él (modo ciego), en imagen y en video.
//! [`archivo`] es la entrada de más alto nivel: recibe y devuelve bytes de archivos.
#![allow(clippy::needless_range_loop)]

pub mod acusar;
pub mod afin;
pub mod archivo;
pub mod capas;
pub(crate) mod carga;
pub mod ciego;
pub mod color;
pub mod dct;
pub mod ecc;
pub mod entrada;
pub(crate) mod error;
pub mod espectro;
pub(crate) mod fft;
pub mod imagen;
pub mod json;
pub mod llaves;
pub(crate) mod logpolar;
pub mod mascara;
pub mod mate;
pub mod metadatos;
pub mod metricas;
pub mod plantilla;
pub mod proyectiva;
#[cfg(any(test, feature = "arnes"))]
pub mod prueba;
pub mod registro;
pub(crate) mod remuestreo;
pub mod respuesta;
pub mod rng;
pub mod sha256;
pub(crate) mod tiempos;
pub mod video;
pub mod visible;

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

/// Píxeles que admite [`PlanoY::nuevo`]: unos 4 GiB, muy por encima de [`entrada::Limites`].
const PIXELES_MAXIMOS: usize = 1 << 30;

impl PlanoY {
    /// Plano en cero. Un tamaño que no cabe en memoria da un plano vacío de `0 x 0` en lugar de un pánico.
    pub fn nuevo(ancho: usize, alto: usize) -> Self {
        match ancho.checked_mul(alto) {
            Some(n) if n <= PIXELES_MAXIMOS => Self {
                ancho,
                alto,
                datos: vec![0.0; n],
            },
            _ => Self {
                ancho: 0,
                alto: 0,
                datos: Vec::new(),
            },
        }
    }

    /// Los campos son públicos, así que los datos pueden no llegar a `ancho x alto`. Quien recibe un plano
    /// de fuera lo comprueba antes de indexarlo.
    pub(crate) fn cabe(&self) -> bool {
        (self.ancho.checked_mul(self.alto)).is_some_and(|n| n <= self.datos.len())
    }

    /// [`Self::cabe`] y además tiene al menos un píxel.
    pub(crate) fn completo(&self) -> bool {
        self.ancho > 0 && self.alto > 0 && self.cabe()
    }

    /// Copia el rectángulo `ancho x alto` con esquina en `(x0, y0)`. Lo que queda fuera del plano se
    /// descarta, y un plano sin píxeles o con datos cortos da un recorte vacío.
    pub fn recorte(&self, x0: usize, y0: usize, ancho: usize, alto: usize) -> Self {
        if !self.completo() {
            return Self::nuevo(0, 0);
        }
        let (x0, y0) = (x0.min(self.ancho), y0.min(self.alto));
        let (ancho, alto) = (ancho.min(self.ancho - x0), alto.min(self.alto - y0));
        let mut datos = Vec::with_capacity(ancho * alto);
        for y in y0..y0 + alto {
            datos.extend_from_slice(&self.datos[y * self.ancho + x0..][..ancho]);
        }
        Self { ancho, alto, datos }
    }
}

/// Modo de detección.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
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
