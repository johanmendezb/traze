//! Remuestreo log-polar (Fourier-Mellin): escalar la imagen desplaza el mapa en el eje radial y
//! rotarla lo desplaza en el angular.

/// Mapa de `radios x angulos` celdas sobre media circunferencia (la magnitud de la DFT de una señal
/// real es simétrica). La fila `i` es el radio `r0 * exp(i * paso)`.
pub(crate) struct LogPolar {
    pub(crate) radios: usize,
    pub angulos: usize,
    pub(crate) r0: f64,
    pub(crate) paso: f64,
    /// Cada fila guarda sus `angulos` celdas dos veces seguidas: un giro es un corrimiento sin
    /// partir la fila.
    pub datos: Vec<f32>,
}

impl LogPolar {
    /// `mag` es la magnitud de una DFT de `n x n`, con la frecuencia cero en el índice 0. `r0` va en
    /// ciclos por píxel. Interpola bilineal.
    pub(crate) fn remuestrear(
        mag: &[f32],
        n: usize,
        r0: f64,
        paso: f64,
        radios: usize,
        angulos: usize,
    ) -> Self {
        assert_eq!(mag.len(), n * n);
        let mut datos = vec![0f32; radios * angulos * 2];
        let giros: Vec<(f64, f64)> = (0..angulos)
            .map(|a| (std::f64::consts::PI * a as f64 / angulos as f64).sin_cos())
            .collect();
        for i in 0..radios {
            let r = r0 * (i as f64 * paso).exp();
            if r >= 0.5 {
                break;
            }
            let fila = &mut datos[i * 2 * angulos..][..2 * angulos];
            for (a, (s, c)) in giros.iter().enumerate() {
                // Sumar n deja las coordenadas positivas.
                let (x, y) = ((r * c + 1.0) * n as f64, (r * s + 1.0) * n as f64);
                let (ix, iy) = (x as usize, y as usize);
                let (tx, ty) = ((x - ix as f64) as f32, (y - iy as f64) as f32);
                let v = |i: usize, j: usize| mag[(j % n) * n + i % n];
                let p = v(ix, iy) * (1.0 - tx) + v(ix + 1, iy) * tx;
                let q = v(ix, iy + 1) * (1.0 - tx) + v(ix + 1, iy + 1) * tx;
                fila[a] = p * (1.0 - ty) + q * ty;
                fila[a + angulos] = fila[a];
            }
        }
        Self {
            radios,
            angulos,
            r0,
            paso,
            datos,
        }
    }

    /// Celda (radio, ángulo) de una frecuencia, sin redondear. El ángulo va módulo media vuelta.
    pub(crate) fn celda(&self, u: f64, v: f64) -> (f64, f64) {
        let r = ((u * u + v * v).sqrt() / self.r0).ln() / self.paso;
        let a = v.atan2(u).rem_euclid(std::f64::consts::PI);
        (r, a / std::f64::consts::PI * self.angulos as f64)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Magnitud con una mancha gaussiana en `(u, v)` y su simétrica.
    fn mancha(n: usize, u: f64, v: f64) -> Vec<f32> {
        let c = |i: usize| (i as f64 / n as f64 + 0.5).rem_euclid(1.0) - 0.5;
        let s = 2.0 * (3.0 / n as f64).powi(2);
        (0..n * n)
            .map(|k| {
                let (x, y) = (c(k % n), c(k / n));
                let g = |a: f64, b: f64| (-((x - a).powi(2) + (y - b).powi(2)) / s).exp();
                (g(u, v) + g(-u, -v)) as f32
            })
            .collect()
    }

    fn maximo(l: &LogPolar) -> (f64, f64) {
        let mut m = (f32::MIN, 0, 0);
        for r in 0..l.radios {
            for a in 0..l.angulos {
                let v = l.datos[r * 2 * l.angulos + a];
                if v > m.0 {
                    m = (v, r, a);
                }
            }
        }
        (m.1 as f64, m.2 as f64)
    }

    #[test]
    fn escalar_es_correr_ln_en_el_radio() {
        let mapa = |u, v| LogPolar::remuestrear(&mancha(1024, u, v), 1024, 0.02, 0.01, 320, 360);
        for (u, v) in [(0.16, 0.08), (0.1, -0.12), (0.02, 0.2)] {
            let (r1, a1) = maximo(&mapa(u, v));
            let (r2, a2) = maximo(&mapa(u / 2.0, v / 2.0));
            // Copia al doble: cada frecuencia baja a la mitad.
            assert!((r1 - r2 - std::f64::consts::LN_2 / 0.01).abs() <= 1.0);
            assert!((a1 - a2).abs() <= 1.0);
        }
    }

    #[test]
    fn rotar_es_correr_en_el_angulo() {
        let mapa = |u, v| LogPolar::remuestrear(&mancha(1024, u, v), 1024, 0.02, 0.01, 320, 360);
        let (s, c) = 5f64.to_radians().sin_cos();
        let (u, v) = (0.15, 0.06);
        let (r1, a1) = maximo(&mapa(u, v));
        let (r2, a2) = maximo(&mapa(c * u - s * v, s * u + c * v));
        assert!((a2 - a1 - 10.0).abs() <= 1.0, "{a1} {a2}");
        assert!((r2 - r1).abs() <= 1.0);
    }

    #[test]
    fn celda_apunta_a_la_mancha() {
        let l = LogPolar::remuestrear(&mancha(1024, 0.11, -0.07), 1024, 0.02, 0.01, 320, 360);
        let ((r, a), (rm, am)) = (l.celda(0.11, -0.07), maximo(&l));
        assert!((r - rm).abs() <= 1.0 && (a - am).abs() <= 1.0);
    }
}
