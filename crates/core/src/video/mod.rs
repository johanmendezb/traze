//! Video como secuencia de cuadros (Y4M o PNG numerados), sin ffmpeg.

pub mod y4m;

/// Reparto temporal: qué parte de la carga lleva cada cuadro.
pub fn reparto_temporal(_n_cuadros: usize, _n_bits: usize) -> Vec<std::ops::Range<usize>> {
    unimplemented!("E7: reparto temporal")
}

/// Empareja cada cuadro sospechoso con un cuadro del original por rasgos (cuadros perdidos y
/// cambio de ritmo). Devuelve el índice del original o `None`.
pub fn resincronizar_cuadros(
    _sospechosos: &[crate::PlanoY],
    _original: &[crate::PlanoY],
) -> Vec<Option<usize>> {
    unimplemented!("E7: resincronización temporal")
}
