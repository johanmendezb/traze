//! DCT-II 8x8 ortonormal y su inversa, escritas a mano (DEC-005).
//! Propiedad exigida: `inversa(directa(b)) == b` con error menor a 1e-4.

pub type Bloque = [f32; 64];

pub fn directa(_b: &Bloque) -> Bloque {
    unimplemented!("E1: DCT 8x8 directa")
}

pub fn inversa(_c: &Bloque) -> Bloque {
    unimplemented!("E1: DCT 8x8 inversa")
}

/// Índices (zigzag) de las frecuencias medias que llevan la carga.
pub const FRECUENCIAS_MEDIAS: &[usize] = &[];
