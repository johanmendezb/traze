//! FFT compleja 1D y 2D (radix 2), escrita a mano. Base de la plantilla de sincronización, la
//! log-polar y la correlación de fase. Las dimensiones deben ser potencias de 2; quien llama
//! rellena con ceros.

use crate::mate;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Complejo {
    pub(crate) re: f32,
    pub(crate) im: f32,
}

impl Complejo {
    pub(crate) fn nuevo(re: f32, im: f32) -> Self {
        Self { re, im }
    }
    pub(crate) fn por(self, o: Self) -> Self {
        Self::nuevo(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
    pub(crate) fn conj(self) -> Self {
        Self::nuevo(self.re, -self.im)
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
#[cfg(test)]
pub(crate) fn fft1d(d: &mut [Complejo], inversa: bool) {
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
pub(crate) struct Fft2d {
    ancho: usize,
    alto: usize,
    planes: [[Plan; 2]; 2],
}

impl Fft2d {
    pub(crate) fn nueva(ancho: usize, alto: usize) -> Self {
        let par = |inv| [Plan::nuevo(ancho, inv), Plan::nuevo(alto, inv)];
        Self {
            ancho,
            alto,
            planes: [par(false), par(true)],
        }
    }

    pub(crate) fn aplicar(&self, datos: &mut [Complejo], inversa: bool) {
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
pub(crate) fn fft2d(datos: &mut [Complejo], ancho: usize, alto: usize, inversa: bool) {
    Fft2d::nueva(ancho, alto).aplicar(datos, inversa);
}

/// Complejo en doble precisión, para quien necesite exactitud y no velocidad.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg(test)]
pub(crate) struct Complejo64 {
    pub(crate) re: f64,
    pub(crate) im: f64,
}

#[cfg(test)]
impl Complejo64 {
    pub(crate) fn nuevo(re: f64, im: f64) -> Self {
        Self { re, im }
    }
    fn giro(angulo: f64) -> Self {
        let (s, c) = mate::seno_coseno(angulo);
        Self::nuevo(c, s)
    }
    fn por(self, o: Self) -> Self {
        Self::nuevo(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
    fn conj(self) -> Self {
        Self::nuevo(self.re, -self.im)
    }
}

/// FFT 1D en f64 de cualquier longitud: radix 2 si es potencia de 2 y Bluestein si no. La inversa
/// divide por la longitud.
#[cfg(test)]
pub(crate) fn fft1d_f64(d: &mut [Complejo64], inversa: bool) {
    let n = d.len();
    if n < 2 {
        return;
    }
    if inversa {
        // La inversa es la directa entre conjugadas.
        d.iter_mut().for_each(|c| *c = c.conj());
        fft1d_f64(d, false);
        let f = 1.0 / n as f64;
        d.iter_mut()
            .for_each(|c| *c = Complejo64::nuevo(c.re * f, -c.im * f));
        return;
    }
    if n.is_power_of_two() {
        radix2(d);
        return;
    }
    // Bluestein: con kt = (k^2 + t^2 - (k - t)^2) / 2, la DFT es una convolución, y esa se hace con
    // potencias de 2.
    let m = (2 * n - 1).next_power_of_two();
    let chirp: Vec<Complejo64> = (0..n)
        .map(|k| {
            // k^2 módulo 2n mantiene pequeño el ángulo.
            let q = (k as u128 * k as u128 % (2 * n) as u128) as f64;
            Complejo64::giro(-std::f64::consts::PI * q / n as f64)
        })
        .collect();
    let mut a = vec![Complejo64::default(); m];
    let mut b = vec![Complejo64::default(); m];
    for k in 0..n {
        a[k] = d[k].por(chirp[k]);
        b[k] = chirp[k].conj();
        b[(m - k) % m] = b[k];
    }
    radix2(&mut a);
    radix2(&mut b);
    a.iter_mut().zip(&b).for_each(|(x, y)| *x = x.por(*y));
    fft1d_f64(&mut a, true);
    for k in 0..n {
        d[k] = a[k].por(chirp[k]);
    }
}

#[cfg(test)]
fn radix2(d: &mut [Complejo64]) {
    let n = d.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if j > i {
            d.swap(i, j);
        }
    }
    let giros: Vec<Complejo64> = (0..n / 2)
        .map(|k| Complejo64::giro(-2.0 * std::f64::consts::PI * k as f64 / n as f64))
        .collect();
    let mut mitad = 1;
    while mitad < n {
        for tramo in d.chunks_exact_mut(2 * mitad) {
            let (a, b) = tramo.split_at_mut(mitad);
            for (k, (x, y)) in a.iter_mut().zip(b).enumerate() {
                let (u, v) = (*x, y.por(giros[k * (n / (2 * mitad))]));
                *x = Complejo64::nuevo(u.re + v.re, u.im + v.im);
                *y = Complejo64::nuevo(u.re - v.re, u.im - v.im);
            }
        }
        mitad *= 2;
    }
}

/// FFT 2D en f64 de cualquier tamaño.
#[cfg(test)]
pub(crate) fn fft2d_f64(datos: &mut [Complejo64], ancho: usize, alto: usize, inversa: bool) {
    assert_eq!(datos.len(), ancho * alto);
    for fila in datos.chunks_exact_mut(ancho.max(1)) {
        fft1d_f64(fila, inversa);
    }
    let mut columna = vec![Complejo64::default(); alto];
    for x in 0..ancho {
        for y in 0..alto {
            columna[y] = datos[y * ancho + x];
        }
        fft1d_f64(&mut columna, inversa);
        for y in 0..alto {
            datos[y * ancho + x] = columna[y];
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

    fn azar64(n: usize, r: &mut Rng) -> Vec<Complejo64> {
        (0..n)
            .map(|_| Complejo64::nuevo(255.0 * r.uniforme(), 255.0 * r.uniforme()))
            .collect()
    }

    fn error_relativo(a: &[Complejo64], b: &[Complejo64]) -> f64 {
        let e = |f: &dyn Fn(usize) -> (f64, f64)| {
            (0..a.len())
                .map(|i| f(i).0.powi(2) + f(i).1.powi(2))
                .sum::<f64>()
                .sqrt()
        };
        e(&|i| (a[i].re - b[i].re, a[i].im - b[i].im)) / e(&|i| (b[i].re, b[i].im))
    }

    #[test]
    fn f64_ida_y_vuelta_en_potencias_de_2_y_mixtos() {
        let mut r = Rng::con_semilla(11);
        for n in [
            1, 2, 3, 7, 12, 64, 97, 100, 360, 1000, 1001, 1024, 1080, 4096,
        ] {
            let d = azar64(n, &mut r);
            let mut f = d.clone();
            fft1d_f64(&mut f, false);
            fft1d_f64(&mut f, true);
            assert!(error_relativo(&f, &d) < 1e-9, "{n}");
        }
        for (w, h) in [(64, 32), (60, 45), (17, 128)] {
            let d = azar64(w * h, &mut r);
            let mut f = d.clone();
            fft2d_f64(&mut f, w, h, false);
            fft2d_f64(&mut f, w, h, true);
            assert!(error_relativo(&f, &d) < 1e-9, "{w}x{h}");
        }
    }

    #[test]
    fn f64_coincide_con_la_dft_directa() {
        let mut r = Rng::con_semilla(12);
        for n in [5, 16, 30, 49, 128] {
            let d = azar64(n, &mut r);
            let directa: Vec<Complejo64> = (0..n)
                .map(|k| {
                    d.iter()
                        .enumerate()
                        .fold(Complejo64::default(), |s, (t, c)| {
                            let a = -2.0 * std::f64::consts::PI * ((k * t) % n) as f64 / n as f64;
                            let v = c.por(Complejo64::nuevo(a.cos(), a.sin()));
                            Complejo64::nuevo(s.re + v.re, s.im + v.im)
                        })
                })
                .collect();
            let mut f = d.clone();
            fft1d_f64(&mut f, false);
            assert!(error_relativo(&f, &directa) < 1e-9, "{n}");
        }
    }

    #[test]
    fn plan_reutilizable_igual_a_la_funcion() {
        let mut r = Rng::con_semilla(13);
        let d: Vec<Complejo> = (0..32 * 64)
            .map(|_| Complejo::nuevo(r.uniforme() as f32, 0.0))
            .collect();
        let plan = Fft2d::nueva(32, 64);
        for inversa in [false, true] {
            let (mut a, mut b) = (d.clone(), d.clone());
            plan.aplicar(&mut a, inversa);
            fft2d(&mut b, 32, 64, inversa);
            assert_eq!(a, b);
        }
    }
}
