//! FFT compleja 1D y 2D (radix 2), escrita a mano. Base de la plantilla de sincronización, la
//! log-polar y la correlación de fase. Las dimensiones deben ser potencias de 2; quien llama
//! rellena con ceros.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Complejo {
    pub re: f32,
    pub im: f32,
}

impl Complejo {
    pub fn nuevo(re: f32, im: f32) -> Self {
        Self { re, im }
    }
    pub fn mul(self, o: Self) -> Self {
        Self::nuevo(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
    pub fn conj(self) -> Self {
        Self::nuevo(self.re, -self.im)
    }
    pub fn norma(self) -> f32 {
        (self.re * self.re + self.im * self.im).sqrt()
    }
}

/// FFT 1D en el lugar (Cooley-Tukey iterativa). La inversa divide por `n`.
pub fn fft1d(d: &mut [Complejo], inversa: bool) {
    let n = d.len();
    assert!(
        n.is_power_of_two(),
        "la FFT necesita longitud potencia de 2"
    );
    if n <= 1 {
        return;
    }
    // Permutación por inversión de bits.
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if j > i {
            d.swap(i, j);
        }
    }
    let signo = if inversa { 1.0 } else { -1.0 };
    let mut largo = 2;
    while largo <= n {
        let ang = signo * 2.0 * std::f64::consts::PI / largo as f64;
        let mitad = largo / 2;
        // Giros calculados en f64 para no acumular error.
        let giros: Vec<Complejo> = (0..mitad)
            .map(|k| {
                let a = ang * k as f64;
                Complejo::nuevo(a.cos() as f32, a.sin() as f32)
            })
            .collect();
        for i in (0..n).step_by(largo) {
            for k in 0..mitad {
                let u = d[i + k];
                let v = d[i + k + mitad].mul(giros[k]);
                d[i + k] = Complejo::nuevo(u.re + v.re, u.im + v.im);
                d[i + k + mitad] = Complejo::nuevo(u.re - v.re, u.im - v.im);
            }
        }
        largo *= 2;
    }
    if inversa {
        let f = 1.0 / n as f32;
        for c in d.iter_mut() {
            c.re *= f;
            c.im *= f;
        }
    }
}

/// FFT 2D por filas y columnas sobre datos en orden de fila.
pub fn fft2d(datos: &mut [Complejo], ancho: usize, alto: usize, inversa: bool) {
    assert_eq!(datos.len(), ancho * alto);
    for fila in datos.chunks_exact_mut(ancho) {
        fft1d(fila, inversa);
    }
    let mut col = vec![Complejo::default(); alto];
    for x in 0..ancho {
        for y in 0..alto {
            col[y] = datos[y * ancho + x];
        }
        fft1d(&mut col, inversa);
        for y in 0..alto {
            datos[y * ancho + x] = col[y];
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::rng::Rng;

    fn dft(d: &[Complejo]) -> Vec<Complejo> {
        let n = d.len();
        (0..n)
            .map(|k| {
                let mut s = (0.0f64, 0.0f64);
                for (t, c) in d.iter().enumerate() {
                    let a = -2.0 * std::f64::consts::PI * (k * t) as f64 / n as f64;
                    s.0 += c.re as f64 * a.cos() - c.im as f64 * a.sin();
                    s.1 += c.re as f64 * a.sin() + c.im as f64 * a.cos();
                }
                Complejo::nuevo(s.0 as f32, s.1 as f32)
            })
            .collect()
    }

    #[test]
    fn coincide_con_dft_directa() {
        let mut r = Rng::con_semilla(9);
        let d: Vec<Complejo> = (0..64)
            .map(|_| Complejo::nuevo(r.uniforme() as f32, r.uniforme() as f32))
            .collect();
        let mut f = d.clone();
        fft1d(&mut f, false);
        for (a, b) in f.iter().zip(dft(&d)) {
            assert!((a.re - b.re).abs() < 1e-3 && (a.im - b.im).abs() < 1e-3);
        }
    }

    #[test]
    fn ida_y_vuelta_2d_propiedad() {
        let mut r = Rng::con_semilla(10);
        for _ in 0..20 {
            let (w, h) = (32, 16);
            let d: Vec<Complejo> = (0..w * h)
                .map(|_| Complejo::nuevo(r.uniforme() as f32 * 255.0, 0.0))
                .collect();
            let mut f = d.clone();
            fft2d(&mut f, w, h, false);
            fft2d(&mut f, w, h, true);
            for (a, b) in f.iter().zip(&d) {
                assert!((a.re - b.re).abs() < 1e-2 && a.im.abs() < 1e-2);
            }
        }
    }
}
