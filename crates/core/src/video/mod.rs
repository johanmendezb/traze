//! Video como secuencia de cuadros (Y4M o PNG numerados), sin ffmpeg (DEC-014).
//!
//! Cada cuadro lleva la palabra completa del comprador en el formato de imagen, con el identificador del
//! clip como contenido. Un cuadro suelto ya basta para detectar, y el orden, el ritmo y los cuadros que
//! falten no importan. El detector suma la evidencia de muchos cuadros.

pub mod ciego;
pub mod informado;
pub mod marcar;
pub mod png;
pub(crate) mod sincronia;
pub mod y4m;

pub use marcar::Marcador;

use crate::{Error, PlanoY, Resultado};

/// Acceso a los cuadros de un clip en cualquier orden, sin cargarlo entero.
pub trait Clip {
    fn cuadros(&self) -> usize;
    /// Luminancia de 0 a 255 del cuadro `i`.
    fn luma(&mut self, i: usize) -> Resultado<PlanoY>;
}

/// Un clip cuyos cuadros miden todos lo mismo. Una carpeta de PNG no lo garantiza.
struct Parejo<'a> {
    clip: &'a mut dyn Clip,
    lados: Option<(usize, usize)>,
}

impl<'a> Parejo<'a> {
    fn nuevo(clip: &'a mut dyn Clip) -> Self {
        Self { clip, lados: None }
    }
}

impl Clip for Parejo<'_> {
    fn cuadros(&self) -> usize {
        self.clip.cuadros()
    }

    fn luma(&mut self, i: usize) -> Resultado<PlanoY> {
        let p = self.clip.luma(i)?;
        if !p.completo() {
            return Err(Error::Dimensiones(
                "un cuadro del clip no tiene todos sus píxeles".into(),
            ));
        }
        if *self.lados.get_or_insert((p.ancho, p.alto)) != (p.ancho, p.alto) {
            return Err(Error::Dimensiones(
                "los cuadros del clip no miden lo mismo".into(),
            ));
        }
        Ok(p)
    }
}
