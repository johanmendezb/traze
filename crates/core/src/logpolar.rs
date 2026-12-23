//! Remuestreo log-polar (Fourier-Mellin): escalar la imagen desplaza el mapa en el eje radial y
//! rotarla lo desplaza en el angular.

/// Mapa de `radios x angulos` celdas sobre media circunferencia (la magnitud de la DFT de una señal
/// real es simétrica). La fila `i` es el radio `r0 * exp(i * paso)`.
pub struct LogPolar {
    pub radios: usize,
    pub angulos: usize,
    pub r0: f64,
    pub paso: f64,
    /// Cada fila guarda sus `angulos` celdas dos veces seguidas: un giro es un corrimiento sin
    /// partir la fila.
    pub datos: Vec<f32>,
}

impl LogPolar {
    /// `mag` es la magnitud de una DFT de `n x n`, con la frecuencia cero en el índice 0. `r0` va en
    /// ciclos por píxel. Interpola bilineal.
    pub fn remuestrear(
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
    pub fn celda(&self, u: f64, v: f64) -> (f64, f64) {
        let r = ((u * u + v * v).sqrt() / self.r0).ln() / self.paso;
        let a = v.atan2(u).rem_euclid(std::f64::consts::PI);
        (r, a / std::f64::consts::PI * self.angulos as f64)
    }
}
