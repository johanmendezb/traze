//! Plantilla de sincronización: picos fijos en la magnitud de la DFT, sembrados por la llave.
//! Sobreviven a escala y rotación; al buscarlos se recupera la transformación geométrica.

use crate::{llaves::LlaveCliente, PlanoY};

/// Transformación estimada que se deshace antes de decodificar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometria {
    pub escala: f32,
    pub rotacion_grados: f32,
    pub dx: f32,
    pub dy: f32,
}

pub fn insertar(_y: &mut PlanoY, _llave: &LlaveCliente) {
    unimplemented!("E2: insertar plantilla en la DFT")
}

/// Modo ciego: escala y rotación por la plantilla en log-polar; traslación por autocorrelación
/// del mosaico periódico de la carga.
pub fn estimar_ciego(_y: &PlanoY, _llave: &LlaveCliente) -> Option<Geometria> {
    unimplemented!("E2: resincronización ciega")
}
