//! Espectro ensanchado: cada bit de la carga se reparte con una secuencia ±1 sembrada por la llave
//! sobre muchos coeficientes de frecuencia media; la carga se repite en un mosaico periódico.

use crate::{llaves::LlaveCliente, PlanoY};

/// Suma la señal de los bits (±1) sobre la Y, ya modulada por la máscara.
pub fn embeber(_y: &mut PlanoY, _bits: &[i8], _llave: &LlaveCliente, _fuerza: f32) {
    unimplemented!("E1: embebido por espectro ensanchado")
}

/// Correlación suave por bit (sin decidir): entrada de la decodificación suave y de Tardos.
pub fn correlar(_y: &PlanoY, _n_bits: usize, _llave: &LlaveCliente) -> Vec<f32> {
    unimplemented!("E1: correlación suave por bit")
}
