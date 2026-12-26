//! Transformación proyectiva (homografía) del original a la copia: lo que hace una cámara al fotografiar una
//! superficie plana. Las afines son el caso con la última fila en (0, 0, 1).

use crate::afin::Afin;

/// Matriz 3x3 en orden de fila, con el último elemento en 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Proyectiva {
    pub m: [f64; 9],
}

impl From<Afin> for Proyectiva {
    fn from(a: Afin) -> Self {
        let (m, t) = (a.m, a.t);
        Self {
            m: [m[0], m[1], t[0], m[2], m[3], t[1], 0.0, 0.0, 1.0],
        }
    }
}

impl Proyectiva {
    pub const IDENTIDAD: Self = Self {
        m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    };

    fn normal(mut m: [f64; 9]) -> Option<Self> {
        let k = m[8];
        if !k.is_finite() || k.abs() < 1e-12 {
            return None;
        }
        m.iter_mut().for_each(|v| *v /= k);
        m.iter().all(|v| v.is_finite()).then_some(Self { m })
    }

    pub(crate) fn es_afin(&self) -> bool {
        self.m[6] == 0.0 && self.m[7] == 0.0
    }

    /// Denominador en un punto. Es positivo delante de la cámara.
    #[inline]
    pub(crate) fn fondo(&self, x: f64, y: f64) -> f64 {
        self.m[6] * x + self.m[7] * y + self.m[8]
    }

    /// Un punto en el horizonte o detrás de la cámara da infinito.
    #[inline]
    pub fn aplicar(&self, x: f64, y: f64) -> (f64, f64) {
        let m = &self.m;
        let w = self.fondo(x, y);
        if w <= 1e-9 {
            return (f64::INFINITY, f64::INFINITY);
        }
        (
            (m[0] * x + m[1] * y + m[2]) / w,
            (m[3] * x + m[4] * y + m[5]) / w,
        )
    }

    /// Primero `otra`, después `self`.
    pub fn tras(&self, otra: &Self) -> Self {
        let (a, b) = (&self.m, &otra.m);
        let m = std::array::from_fn(|k| (0..3).map(|i| a[k / 3 * 3 + i] * b[i * 3 + k % 3]).sum());
        Self::normal(m).unwrap_or(Self { m })
    }

    /// `None` si aplasta la imagen.
    pub fn inversa(&self) -> Option<Self> {
        let m = &self.m;
        let c = |i: usize, j: usize| {
            let (a, b) = ((i + 1) % 3, (i + 2) % 3);
            let (d, e) = ((j + 1) % 3, (j + 2) % 3);
            m[a * 3 + d] * m[b * 3 + e] - m[a * 3 + e] * m[b * 3 + d]
        };
        let det = (0..3).map(|j| m[j] * c(0, j)).sum::<f64>();
        if !det.is_finite() || det.abs() < 1e-12 {
            return None;
        }
        Self::normal(std::array::from_fn(|k| c(k % 3, k / 3) / det))
    }

    /// La afín tangente en un punto del original.
    pub fn afin_en(&self, x: f64, y: f64) -> Afin {
        let m = &self.m;
        let w = self.fondo(x, y);
        let (px, py) = self.aplicar(x, y);
        let a = [
            (m[0] - px * m[6]) / w,
            (m[1] - px * m[7]) / w,
            (m[3] - py * m[6]) / w,
            (m[4] - py * m[7]) / w,
        ];
        Afin {
            m: a,
            t: [px - a[0] * x - a[1] * y, py - a[2] * x - a[3] * y],
        }
    }

    /// La que lleva cada punto de `de` a su par de `a` (cuatro puntos, sin tres en línea).
    pub fn de_puntos(de: [(f64, f64); 4], a: [(f64, f64); 4]) -> Option<Self> {
        let mut s = Sistema::nuevo();
        for ((x, y), (u, v)) in de.into_iter().zip(a) {
            s.agregar([x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y], u, 1.0);
            s.agregar([0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y], v, 1.0);
        }
        let h = s.resolver()?;
        let mut m = [1.0; 9];
        m[..8].copy_from_slice(&h);
        Some(Self { m })
    }
}

/// Mínimos cuadrados con peso de ocho incógnitas.
pub(crate) struct Sistema {
    a: [[f64; 9]; 8],
}

impl Sistema {
    pub(crate) fn nuevo() -> Self {
        Self { a: [[0.0; 9]; 8] }
    }

    pub(crate) fn agregar(&mut self, f: [f64; 8], v: f64, peso: f64) {
        for i in 0..8 {
            for j in 0..8 {
                self.a[i][j] += peso * f[i] * f[j];
            }
            self.a[i][8] += peso * f[i] * v;
        }
    }

    /// Gauss con pivote, tras llevar la diagonal a 1. `None` si las observaciones no bastan.
    pub(crate) fn resolver(mut self) -> Option<[f64; 8]> {
        let d: Vec<f64> = (0..8).map(|i| self.a[i][i].sqrt()).collect();
        if d.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return None;
        }
        for i in 0..8 {
            for j in 0..8 {
                self.a[i][j] /= d[i] * d[j];
            }
            self.a[i][8] /= d[i];
        }
        for i in 0..8 {
            let p = (i..8).max_by(|x, y| self.a[*x][i].abs().total_cmp(&self.a[*y][i].abs()))?;
            self.a.swap(i, p);
            if self.a[i][i].abs() < 1e-13 {
                return None;
            }
            for r in 0..8 {
                if r != i {
                    let k = self.a[r][i] / self.a[i][i];
                    for c in i..9 {
                        self.a[r][c] -= k * self.a[i][c];
                    }
                }
            }
        }
        Some(std::array::from_fn(|i| self.a[i][8] / self.a[i][i] / d[i]))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::rng::Rng;

    fn al_azar(r: &mut Rng) -> Proyectiva {
        let mut u = |k: f64| k * (2.0 * r.uniforme() - 1.0);
        Proyectiva {
            m: [
                1.0 + u(0.3),
                u(0.3),
                u(50.0),
                u(0.3),
                1.0 + u(0.3),
                u(50.0),
                u(5e-4),
                u(5e-4),
                1.0,
            ],
        }
    }

    #[test]
    fn inversa_composicion_y_puntos() {
        let mut r = Rng::con_semilla(1);
        for _ in 0..500 {
            let (a, b) = (al_azar(&mut r), al_azar(&mut r));
            let p = [(0.0, 0.0), (300.0, 0.0), (0.0, 200.0), (300.0, 200.0)];
            let q = p.map(|(x, y)| a.aplicar(x, y));
            let c = Proyectiva::de_puntos(p, q).unwrap();
            let i = a.inversa().unwrap();
            let ab = a.tras(&b);
            for (x, y) in [(10.0, 20.0), (250.0, 130.0), (-20.0, 90.0)] {
                let cerca = |p: (f64, f64), q: (f64, f64)| {
                    assert!((p.0 - q.0).abs() + (p.1 - q.1).abs() < 1e-5, "{p:?} {q:?}");
                };
                let (u, v) = a.aplicar(x, y);
                cerca(i.aplicar(u, v), (x, y));
                cerca(c.aplicar(x, y), (u, v));
                let (s, t) = b.aplicar(x, y);
                cerca(ab.aplicar(x, y), a.aplicar(s, t));
                let l = a.afin_en(x, y);
                cerca(l.aplicar(x, y), (u, v));
                let (h, k) = (a.aplicar(x + 0.01, y), l.aplicar(x + 0.01, y));
                cerca(h, k);
            }
        }
    }

    #[test]
    fn puntos_en_linea_no_dan_transformacion() {
        let p = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (3.0, 0.0)];
        assert!(Proyectiva::de_puntos(p, p).is_none());
        assert!(Proyectiva { m: [0.0; 9] }.inversa().is_none());
    }
}
