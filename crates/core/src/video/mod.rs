//! Video como secuencia de cuadros (Y4M o PNG numerados), sin ffmpeg (DEC-014).
//!
//! Cada cuadro lleva la palabra completa del comprador en el formato de imagen, con el identificador del
//! clip como contenido. Un cuadro suelto ya basta para detectar, y el orden, el ritmo y los cuadros que
//! falten no importan. El detector suma la evidencia de muchos cuadros.

pub mod ciego;
pub mod informado;
pub mod marcar;
pub mod sincronia;
pub mod y4m;

pub use marcar::Marcador;

use crate::{PlanoY, Resultado};

/// Acceso a los cuadros de un clip en cualquier orden, sin cargarlo entero.
pub trait Clip {
    fn cuadros(&self) -> usize;
    /// Luminancia de 0 a 255 del cuadro `i`.
    fn luma(&mut self, i: usize) -> Resultado<PlanoY>;
}
