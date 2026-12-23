//! FFT compleja 1D y 2D (radix 2), escrita a mano. Base de la plantilla de sincronización, la
//! log-polar y la correlación de fase. Las dimensiones deben ser potencias de 2; quien llama
//! rellena con ceros.

use crate::mate;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Complejo {
    pub re: f32,
    pub im: f32,
}

impl Complejo {
    pub fn nuevo(re: f32, im: f32) -> Self {
        Self { re, im }
    }
    pub fn por(self, o: Self) -> Self {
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

/// Giros de todas las etapas para una longitud y un sentido, calculados una sola vez en f64.
struct Plan {
    n: usize,
    giros: Vec<Complejo>,
    inversa: bool,
}

impl Plan {
    fn nuevo(n: usize, inversa: bool) -> Self {
        assert!(
            n.is_power_of_two(),
            "la FFT necesita longitud potencia de 2"
        );
        let signo = if inversa { 1.0 } else { -1.0 };
        let mut giros = Vec::with_capacity(n);
        let mut mitad = 1;
        while mitad < n {
            for k in 0..mitad {
                let (s, c) =
                    mate::seno_coseno(signo * std::f64::consts::PI * k as f64 / mitad as f64);
                giros.push(Complejo::nuevo(c as f32, s as f32));
            }
            mitad *= 2;
        }
        Self { n, giros, inversa }
    }

    /// Cooley-Tukey iterativa en el lugar. La inversa divide por `n`.
    fn aplicar(&self, d: &mut [Complejo]) {
        let n = self.n;
        assert_eq!(d.len(), n);
        if n == 1 {
            return;
        }
        let bits = n.trailing_zeros();
        for i in 0..n {
            let j = i.reverse_bits() >> (usize::BITS - bits);
            if j > i {
                d.swap(i, j);
            }
        }
        let mut mitad = 1;
        while mitad < n {
            let giros = &self.giros[mitad - 1..2 * mitad - 1];
            for tramo in d.chunks_exact_mut(2 * mitad) {
                let (a, b) = tramo.split_at_mut(mitad);
                for ((x, y), g) in a.iter_mut().zip(b).zip(giros) {
                    let v = y.por(*g);
                    let u = *x;
                    *x = Complejo::nuevo(u.re + v.re, u.im + v.im);
                    *y = Complejo::nuevo(u.re - v.re, u.im - v.im);
                }
            }
            mitad *= 2;
        }
        if self.inversa {
            let f = 1.0 / n as f32;
            for c in d.iter_mut() {
                c.re *= f;
                c.im *= f;
            }
        }
    }
}

/// FFT 1D en el lugar. La inversa divide por `n`.
pub fn fft1d(d: &mut [Complejo], inversa: bool) {
    Plan::nuevo(d.len(), inversa).aplicar(d);
}

/// Transpuesta por baldosas, para no recorrer columnas saltando de línea de caché.
fn transponer(d: &[Complejo], ancho: usize, alto: usize) -> Vec<Complejo> {
    const B: usize = 32;
    let mut t = vec![Complejo::default(); d.len()];
    for y0 in (0..alto).step_by(B) {
        for x0 in (0..ancho).step_by(B) {
            for y in y0..(y0 + B).min(alto) {
                for x in x0..(x0 + B).min(ancho) {
                    t[x * alto + y] = d[y * ancho + x];
                }
            }
        }
    }
    t
}

/// FFT 2D directa e inversa de un tamaño fijo, con los giros ya calculados.
pub struct Fft2d {
    ancho: usize,
    alto: usize,
    planes: [[Plan; 2]; 2],
}

impl Fft2d {
    pub fn nueva(ancho: usize, alto: usize) -> Self {
        let par = |inv| [Plan::nuevo(ancho, inv), Plan::nuevo(alto, inv)];
        Self {
            ancho,
            alto,
            planes: [par(false), par(true)],
        }
    }

    pub fn aplicar(&self, datos: &mut [Complejo], inversa: bool) {
        assert_eq!(datos.len(), self.ancho * self.alto);
        let [filas, columnas] = &self.planes[inversa as usize];
        for fila in datos.chunks_exact_mut(self.ancho) {
            filas.aplicar(fila);
        }
        let mut t = transponer(datos, self.ancho, self.alto);
        for fila in t.chunks_exact_mut(self.alto) {
            columnas.aplicar(fila);
        }
        datos.copy_from_slice(&transponer(&t, self.alto, self.ancho));
    }
}

/// FFT 2D por filas y columnas sobre datos en orden de fila.
pub fn fft2d(datos: &mut [Complejo], ancho: usize, alto: usize, inversa: bool) {
    assert_eq!(datos.len(), ancho * alto);
    let p = Plan::nuevo(ancho, inversa);
    for fila in datos.chunks_exact_mut(ancho) {
        p.aplicar(fila);
    }
    let mut t = transponer(datos, ancho, alto);
    let p = Plan::nuevo(alto, inversa);
    for fila in t.chunks_exact_mut(alto) {
        p.aplicar(fila);
    }
    datos.copy_from_slice(&transponer(&t, alto, ancho));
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
