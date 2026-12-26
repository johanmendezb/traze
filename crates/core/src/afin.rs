//! Transformación afín entre el original y la copia, e interpolación bicúbica del detector.

use crate::PlanoY;

/// `copia = m * original + t`, en píxeles y con el centro del píxel `i` en la coordenada `i`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Afin {
    /// Matriz 2x2 en orden de fila.
    pub m: [f64; 4],
    pub t: [f64; 2],
}

impl Afin {
    pub const IDENTIDAD: Self = Self {
        m: [1.0, 0.0, 0.0, 1.0],
        t: [0.0, 0.0],
    };

    /// Rotación de `grados` y escala por eje (primero la escala, luego la rotación), con volteo
    /// horizontal previo si `volteo`.
    pub fn de_partes(sx: f64, sy: f64, grados: f64, volteo: bool) -> Self {
        let (s, c) = grados.to_radians().sin_cos();
        let v = if volteo { -1.0 } else { 1.0 };
        Self {
            m: [c * sx * v, -s * sy, s * sx * v, c * sy],
            t: [0.0, 0.0],
        }
    }

    #[inline]
    pub fn aplicar(&self, x: f64, y: f64) -> (f64, f64) {
        let m = &self.m;
        (
            m[0] * x + m[1] * y + self.t[0],
            m[2] * x + m[3] * y + self.t[1],
        )
    }

    pub(crate) fn determinante(&self) -> f64 {
        self.m[0] * self.m[3] - self.m[1] * self.m[2]
    }

    /// `None` si aplasta la imagen.
    pub fn inversa(&self) -> Option<Self> {
        let d = self.determinante();
        if !d.is_finite() || d.abs() < 1e-9 {
            return None;
        }
        let m = [self.m[3] / d, -self.m[1] / d, -self.m[2] / d, self.m[0] / d];
        let t = [
            -(m[0] * self.t[0] + m[1] * self.t[1]),
            -(m[2] * self.t[0] + m[3] * self.t[1]),
        ];
        Some(Self { m, t })
    }

    /// Primero `otra`, después `self`.
    pub fn tras(&self, otra: &Self) -> Self {
        let (a, b) = (&self.m, &otra.m);
        let (tx, ty) = self.aplicar(otra.t[0], otra.t[1]);
        Self {
            m: [
                a[0] * b[0] + a[1] * b[2],
                a[0] * b[1] + a[1] * b[3],
                a[2] * b[0] + a[3] * b[2],
                a[2] * b[1] + a[3] * b[3],
            ],
            t: [tx, ty],
        }
    }

    pub fn volteada(&self) -> bool {
        self.determinante() < 0.0
    }

    /// Escala media: raíz del cambio de área.
    pub fn escala(&self) -> f64 {
        self.determinante().abs().sqrt()
    }

    /// Rotación en grados, de -180 a 180, sin contar el volteo horizontal.
    pub fn rotacion(&self) -> f64 {
        let v = if self.volteada() { -1.0 } else { 1.0 };
        let m = [self.m[0] * v, self.m[1], self.m[2] * v, self.m[3]];
        (m[2] - m[1]).atan2(m[0] + m[3]).to_degrees()
    }
}

/// Pesos de Catmull-Rom para una fracción.
#[inline]
pub(crate) fn cubicos(f: f32) -> [f32; 4] {
    let (f2, f3) = (f * f, f * f * f);
    [
        -0.5 * f3 + f2 - 0.5 * f,
        1.5 * f3 - 2.5 * f2 + 1.0,
        -1.5 * f3 + 2.0 * f2 + 0.5 * f,
        0.5 * f3 - 0.5 * f2,
    ]
}

/// Muestra bicúbica; `None` si el punto cae fuera del plano.
#[inline]
pub fn bicubica(p: &PlanoY, x: f64, y: f64) -> Option<f32> {
    if !p.completo() {
        return None;
    }
    if !(x >= 0.0 && y >= 0.0 && x <= (p.ancho - 1) as f64 && y <= (p.alto - 1) as f64) {
        return None;
    }
    let (ix, iy) = (x as usize, y as usize);
    let (wx, wy) = (
        cubicos((x - ix as f64) as f32),
        cubicos((y - iy as f64) as f32),
    );
    let mut s = 0.0;
    if ix >= 1 && iy >= 1 && ix + 2 < p.ancho && iy + 2 < p.alto {
        for (j, w) in wy.iter().enumerate() {
            let f = &p.datos[(iy + j - 1) * p.ancho + ix - 1..][..4];
            s += w * (f[0] * wx[0] + f[1] * wx[1] + f[2] * wx[2] + f[3] * wx[3]);
        }
    } else {
        for (j, w) in wy.iter().enumerate() {
            let yy = (iy + j).saturating_sub(1).min(p.alto - 1);
            for (i, v) in wx.iter().enumerate() {
                let xx = (ix + i).saturating_sub(1).min(p.ancho - 1);
                s += w * v * p.datos[yy * p.ancho + xx];
            }
        }
    }
    Some(s)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{propiedad, prueba::*};

    #[test]
    fn inversa_composicion_y_lectura_de_partes() {
        propiedad!(
            "afin",
            10_000,
            |g| (
                (g.real(0.4, 2.5), g.real(-179.0, 179.0)),
                (g.real(-300.0, 300.0), g.entero(0, 1))
            ),
            |&((e, grados), (t, v)): &((f64, f64), (f64, u64))| {
                if e < 0.1 {
                    return Ok(());
                }
                let mut a = Afin::de_partes(e, e, grados, v == 1);
                a.t = [t, -t / 2.0];
                exigir((a.escala() - e).abs() < 1e-9, "escala")?;
                exigir((a.rotacion() - grados).abs() < 1e-6, "rotación")?;
                exigir(a.volteada() == (v == 1), "volteo")?;
                let i = a.inversa().ok_or("sin inversa")?.tras(&a);
                let (x, y) = i.aplicar(12.0, -7.0);
                exigir(
                    (x - 12.0).abs() < 1e-6 && (y + 7.0).abs() < 1e-6,
                    "la inversa no deshace",
                )
            }
        );
    }

    #[test]
    fn bicubica_exacta_en_la_rejilla_y_en_rampas() {
        let mut p = PlanoY::nuevo(20, 16);
        for (i, v) in p.datos.iter_mut().enumerate() {
            *v = 3.0 * (i % 20) as f32 - 2.0 * (i / 20) as f32;
        }
        assert_eq!(bicubica(&p, 4.0, 5.0), Some(2.0));
        let v = bicubica(&p, 7.3, 8.6).unwrap();
        assert!((v - (3.0 * 7.3 - 2.0 * 8.6)).abs() < 1e-4);
        assert!(bicubica(&p, -0.1, 3.0).is_none() && bicubica(&p, 3.0, 15.5).is_none());
        assert!(bicubica(&p, 19.0, 15.0).is_some() && bicubica(&p, f64::NAN, 1.0).is_none());
    }
}
