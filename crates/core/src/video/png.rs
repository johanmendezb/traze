//! Secuencias de cuadros PNG numerados en una carpeta (DEC-014).

use std::path::{Path, PathBuf};

use super::Clip;
use crate::{
    color,
    entrada::{decodificar, Limites},
    sha256::Sha256,
    Error, IdContenido, PlanoY, Resultado,
};

pub struct Secuencia {
    archivos: Vec<PathBuf>,
    limites: Limites,
}

/// Número con que termina el nombre, sin la extensión.
fn numero(ruta: &Path) -> Option<u64> {
    let nombre = ruta.file_stem()?.to_str()?;
    let corte = nombre.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    nombre[corte..].parse().ok()
}

impl Secuencia {
    /// Los PNG de la carpeta en orden numérico. Puede haber huecos en la numeración, no repetidos.
    pub fn abrir(carpeta: &Path, limites: Limites) -> Resultado<Self> {
        let mut v = Vec::new();
        for e in std::fs::read_dir(carpeta)? {
            let ruta = e?.path();
            let png = (ruta.extension()).is_some_and(|x| x.eq_ignore_ascii_case("png"));
            if !png {
                continue;
            }
            let n = numero(&ruta).ok_or_else(|| {
                Error::FormatoInvalido(format!("{} no termina en un número", ruta.display()))
            })?;
            v.push((n, ruta));
            limites.comprobar_cuadros(v.len() as u64)?;
        }
        v.sort();
        if v.windows(2).any(|w| w[0].0 == w[1].0) {
            return Err(Error::FormatoInvalido(
                "hay dos cuadros PNG con el mismo número".into(),
            ));
        }
        if v.is_empty() {
            return Err(Error::FormatoInvalido(
                "la carpeta no tiene cuadros PNG".into(),
            ));
        }
        Ok(Self {
            archivos: v.into_iter().map(|x| x.1).collect(),
            limites,
        })
    }

    pub fn archivos(&self) -> &[PathBuf] {
        &self.archivos
    }

    fn bytes(&self, i: usize) -> Resultado<Vec<u8>> {
        let ruta = (self.archivos.get(i))
            .ok_or_else(|| Error::FormatoInvalido("cuadro fuera del clip".into()))?;
        self.limites
            .comprobar_bytes(std::fs::metadata(ruta)?.len())?;
        Ok(std::fs::read(ruta)?)
    }

    pub fn cuadro(&self, i: usize) -> Resultado<image::DynamicImage> {
        decodificar(&self.bytes(i)?, &self.limites)
    }

    /// Resumen del número de cuadros y de los bytes de cada archivo con su largo, en orden.
    pub fn contenido(&self) -> Resultado<IdContenido> {
        let mut h = Sha256::default();
        h.agregar(b"traze secuencia png");
        h.agregar(&(self.archivos.len() as u64).to_le_bytes());
        for i in 0..self.archivos.len() {
            let b = self.bytes(i)?;
            h.agregar(&(b.len() as u64).to_le_bytes());
            h.agregar(&b);
        }
        Ok(IdContenido(h.terminar()))
    }
}

impl Clip for Secuencia {
    fn cuadros(&self) -> usize {
        self.archivos.len()
    }

    fn luma(&mut self, i: usize) -> Resultado<PlanoY> {
        Ok(color::luminancia(&self.cuadro(i)?.to_rgb8()))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn numero_al_final_del_nombre() {
        for (n, v) in [
            ("a/cuadro_0012.png", Some(12)),
            ("7.png", Some(7)),
            ("clip2_x.png", None),
            ("v2-010.PNG", Some(10)),
            ("99999999999999999999999.png", None),
        ] {
            assert_eq!(numero(Path::new(n)), v, "{n}");
        }
    }
}
