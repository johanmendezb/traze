//! Acusación por código de Tardos simétrico (Škorić y otros): unos 600 bits para 1.000
//! compradores, hasta 3 coludidos y error de 1e-3. Umbral de unos 4,75 sigma, calibrado con datos.

pub mod calibracion;

use crate::rng::Rng;

/// Parámetros del código para un archivo.
#[derive(Clone, Debug)]
pub struct ParametrosTardos {
    pub n_compradores: usize,
    pub longitud: usize,
    pub max_coludidos: usize,
    pub epsilon: f64,
}

impl Default for ParametrosTardos {
    fn default() -> Self {
        Self {
            n_compradores: 1000,
            longitud: 600,
            max_coludidos: 3,
            epsilon: 1e-3,
        }
    }
}

/// Probabilidades secretas por posición (distribución arcoseno recortada).
pub fn sortear_probabilidades(_p: &ParametrosTardos, _rng: &mut Rng) -> Vec<f64> {
    unimplemented!("E2: probabilidades de Tardos")
}

/// Palabra de código de un comprador.
pub fn palabra(_probabilidades: &[f64], _indice_comprador: usize, _rng: &mut Rng) -> Vec<u8> {
    unimplemented!("E2: palabra de Tardos")
}

/// Puntaje simétrico a partir de las correlaciones suaves (sirve para mezclas).
pub fn puntaje(_probabilidades: &[f64], _palabra: &[u8], _suaves: &[f32]) -> f64 {
    unimplemented!("E2: puntaje simétrico")
}
