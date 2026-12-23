//! DCT-II 8x8 ortonormal y su inversa, escritas a mano (DEC-005).
//! Propiedad exigida: `inversa(directa(b)) == b` con error menor a 1e-4.
//!
//! Convención: bloque en orden de fila, índice `y * 8 + x`; coeficiente `(u, v)` (u horizontal,
//! v vertical) en el índice `v * 8 + u`.

use std::sync::OnceLock;

pub type Bloque = [f32; 64];

/// Tabla `C[k][n] = a(k) cos((2n + 1) k pi / 16)`, con `a(0) = sqrt(1/8)` y `a(k) = sqrt(2/8)`.
pub fn tabla() -> &'static [[f32; 8]; 8] {
    static T: OnceLock<[[f32; 8]; 8]> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = [[0f32; 8]; 8];
        for (k, fila) in t.iter_mut().enumerate() {
            let a = if k == 0 {
                (1.0f64 / 8.0).sqrt()
            } else {
                (2.0f64 / 8.0).sqrt()
            };
            for (n, c) in fila.iter_mut().enumerate() {
                *c = (a * (((2 * n + 1) as f64) * k as f64 * std::f64::consts::PI / 16.0).cos())
                    as f32;
            }
        }
        t
    })
}

pub fn directa(b: &Bloque) -> Bloque {
    let c = tabla();
    let mut tmp = [0f32; 64];
    // Filas: tmp[y][u] = sum_x C[u][x] b[y][x]
    for y in 0..8 {
        for u in 0..8 {
            let mut s = 0.0;
            for x in 0..8 {
                s += c[u][x] * b[y * 8 + x];
            }
            tmp[y * 8 + u] = s;
        }
    }
    let mut out = [0f32; 64];
    for v in 0..8 {
        for u in 0..8 {
            let mut s = 0.0;
            for y in 0..8 {
                s += c[v][y] * tmp[y * 8 + u];
            }
            out[v * 8 + u] = s;
        }
    }
    out
}

pub fn inversa(co: &Bloque) -> Bloque {
    let c = tabla();
    let mut tmp = [0f32; 64];
    // Columnas: tmp[y][u] = sum_v C[v][y] co[v][u]
    for y in 0..8 {
        for u in 0..8 {
            let mut s = 0.0;
            for v in 0..8 {
                s += c[v][y] * co[v * 8 + u];
            }
            tmp[y * 8 + u] = s;
        }
    }
    let mut out = [0f32; 64];
    for y in 0..8 {
        for x in 0..8 {
            let mut s = 0.0;
            for u in 0..8 {
                s += c[u][x] * tmp[y * 8 + u];
            }
            out[y * 8 + x] = s;
        }
    }
    out
}

/// Función base del coeficiente de índice `k` (orden de fila) en el dominio de píxeles.
pub fn base(k: usize) -> Bloque {
    let c = tabla();
    let (u, v) = (k % 8, k / 8);
    let mut b = [0f32; 64];
    for y in 0..8 {
        for x in 0..8 {
            b[y * 8 + x] = c[v][y] * c[u][x];
        }
    }
    b
}

/// Índices (orden de fila, `v * 8 + u`) de las frecuencias medias que llevan la carga, ordenados
/// por el paso de cuantización de la tabla de luminancia JPEG estándar (de menor a mayor).
///
/// Se eligen `(u, v)` con `2 <= u + v <= 5` y `u, v <= 3`: la frecuencia más alta es 3/16 ciclos por
/// píxel, por debajo del límite de Nyquist que deja una escala de 0,5x (1/4), y las más bajas
/// (DC, (1,0) y (0,1)) quedan fuera porque se ven como manchas. El orden importa: los bloques
/// planos solo usan las primeras, que son las que mejor sobreviven a JPEG (ver `mascara`).
pub const FRECUENCIAS_MEDIAS: &[usize] = &[
    2,  // (2,0), paso 10 en calidad 50
    9,  // (1,1), 12
    17, // (1,2), 13
    16, // (0,2), 14
    10, // (2,1), 14
    24, // (0,3), 14
    3,  // (3,0), 16
    18, // (2,2), 16
    25, // (1,3), 17
    11, // (3,1), 19
    26, // (2,3), 22
    19, // (3,2), 24
];

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn ida_y_vuelta_propiedad() {
        let mut r = Rng::con_semilla(0xD0C7);
        for _ in 0..2000 {
            let mut b = [0f32; 64];
            let escala = (r.uniforme() * 255.0) as f32;
            for v in b.iter_mut() {
                *v = (r.uniforme() as f32 * 2.0 - 1.0) * escala;
            }
            let c = inversa(&directa(&b));
            for i in 0..64 {
                let tol = 1e-4 * (1.0 + escala);
                assert!((c[i] - b[i]).abs() < tol, "error {}", (c[i] - b[i]).abs());
            }
        }
    }

    #[test]
    fn ida_y_vuelta_rango_unitario() {
        let mut r = Rng::con_semilla(3);
        for _ in 0..2000 {
            let mut b = [0f32; 64];
            for v in b.iter_mut() {
                *v = r.uniforme() as f32;
            }
            let c = inversa(&directa(&b));
            for i in 0..64 {
                assert!((c[i] - b[i]).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn conserva_energia_y_dc() {
        let b = [10f32; 64];
        let c = directa(&b);
        assert!((c[0] - 80.0).abs() < 1e-3);
        assert!(c[1..].iter().all(|v| v.abs() < 1e-3));
    }

    #[test]
    fn base_coincide_con_inversa() {
        for &k in FRECUENCIAS_MEDIAS {
            let mut co = [0f32; 64];
            co[k] = 1.0;
            let a = inversa(&co);
            let b = base(k);
            for i in 0..64 {
                assert!((a[i] - b[i]).abs() < 1e-6);
            }
        }
    }
}
