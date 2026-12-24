//! Embebido de video. Lo que depende de la llave, el contenido y el comprador se prepara una vez por clip.

use super::y4m::{Cuadro, Escritor, Lector, Rango};
use crate::{
    acusar,
    carga::{IdContenido, VersionAlgoritmo},
    color, dct,
    espectro::{self, Ensanchado, MOSAICO_BLOQUES, MSE_MAXIMO},
    llaves::LlaveCliente,
    mascara::{self, Reparto},
    Resultado,
};
use std::io::{BufRead, Write};

/// Tablas de un comprador en un clip. No guarda estado entre cuadros: se puede usar desde varios hilos.
pub struct Marcador {
    /// Patrón de 64 píxeles por bloque del mosaico y número de frecuencias activas.
    patrones: Vec<[f32; 64]>,
}

/// Plano de 8 bits que se marca en el sitio.
struct Lienzo<'a> {
    datos: &'a mut [u8],
    ancho: usize,
    rango: Rango,
}

impl Marcador {
    /// `id` es el índice del comprador, de 0 a 1.023.
    pub fn nuevo(id: u16, llave: &LlaveCliente, contenido: &IdContenido) -> Self {
        let v = VersionAlgoritmo::ACTUAL;
        let bits = acusar::palabra_de(v, llave, contenido, id);
        Self {
            patrones: Ensanchado::de_llave(v, llave, contenido).patrones(&bits),
        }
    }

    /// Marca un plano Y de 8 bits en el sitio.
    pub fn marcar_y(&self, y: &mut [u8], ancho: usize, alto: usize, rango: Rango) {
        assert_eq!(y.len(), ancho * alto);
        let l = Lienzo {
            datos: y,
            ancho,
            rango,
        };
        let pesos = pesos(&l, alto);
        self.sumar(l, &pesos);
    }

    /// Marca un cuadro RGB (secuencias PNG). Da lo mismo que `capas::marcar_rgb`.
    pub fn marcar_rgb(&self, rgb: &mut image::RgbImage) {
        let y = color::luminancia(rgb);
        let pesos = espectro::pesos_bloque(&y, 1.0);
        let datos: &mut [u8] = rgb;
        let nf = dct::FRECUENCIAS_MEDIAS.len();
        let (w, bw) = (y.ancho, y.ancho / 8);
        for (k, r) in pesos.iter().enumerate() {
            let (bx, by) = (k % bw, k / bw);
            let tb = (by % MOSAICO_BLOQUES) * MOSAICO_BLOQUES + bx % MOSAICO_BLOQUES;
            let p = &self.patrones[tb * nf + r.activos - 1];
            for (f, p) in p.chunks_exact(8).enumerate() {
                let i = 3 * ((by * 8 + f) * w + bx * 8);
                for (px, p) in datos[i..i + 24].chunks_exact_mut(3).zip(p) {
                    for c in px {
                        *c = (*c as f32 + r.amplitud * p).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }

    fn sumar(&self, l: Lienzo, pesos: &[Reparto]) {
        let nf = dct::FRECUENCIAS_MEDIAS.len();
        let (_, k) = l.rango.escala();
        // Los valores fuera de rango que ya traía el original no se tocan más de lo necesario.
        let (lo, hi) = match l.rango {
            Rango::Limitado => (1.0, 254.0),
            Rango::Completo => (0.0, 255.0),
        };
        let bw = l.ancho / 8;
        for (by, fila) in pesos.chunks_exact(bw.max(1)).enumerate() {
            let franja = &mut l.datos[by * 8 * l.ancho..][..8 * l.ancho];
            for (bx, r) in fila.iter().enumerate() {
                let tb = (by % MOSAICO_BLOQUES) * MOSAICO_BLOQUES + bx % MOSAICO_BLOQUES;
                let p = &self.patrones[tb * nf + r.activos - 1];
                let a = r.amplitud * k;
                for (f, p) in p.chunks_exact(8).enumerate() {
                    let d = &mut franja[f * l.ancho + bx * 8..][..8];
                    for (d, p) in d.iter_mut().zip(p) {
                        // Sumar 0,5 y truncar redondea igual que `round` en valores positivos.
                        *d = ((*d as f32 + a * p).clamp(lo, hi) + 0.5) as u8;
                    }
                }
            }
        }
    }
}

/// Reparto de cada bloque completo con el mismo tope de error que en imágenes (`espectro::pesos_bloque`).
fn pesos(l: &Lienzo, alto: usize) -> Vec<Reparto> {
    let (negro, k) = l.rango.escala();
    let f = 1.0 / k;
    let (bw, bh) = (l.ancho / 8, alto / 8);
    let mut g = Vec::with_capacity(bw * bh);
    let mut s = vec![0u32; bw];
    let mut s2 = vec![0u32; bw];
    for by in 0..bh {
        s.fill(0);
        s2.fill(0);
        for fy in 0..8 {
            let fila = &l.datos[(by * 8 + fy) * l.ancho..][..bw * 8];
            for ((b, s), s2) in fila.chunks_exact(8).zip(&mut s).zip(&mut s2) {
                *s += b.iter().map(|v| *v as u32).sum::<u32>();
                *s2 += b.iter().map(|v| *v as u32 * *v as u32).sum::<u32>();
            }
        }
        for (s, s2) in s.iter().zip(&s2) {
            let m = *s as f32 / 64.0;
            let v = (64 * *s2 - *s * *s) as f32 / 4096.0;
            g.push(mascara::reparto(v * f * f, (m - negro) * f));
        }
    }
    let e: f32 = g
        .iter()
        .map(|r| r.amplitud * r.amplitud * r.activos as f32)
        .sum();
    let mse = e / l.datos.len().max(1) as f32;
    if mse > MSE_MAXIMO {
        let f = (MSE_MAXIMO / mse).sqrt();
        g.iter_mut().for_each(|r| r.amplitud *= f);
    }
    g
}

/// Reparto por bloque de un plano Y. Sirve para medir el parpadeo.
pub fn pesos_y(y: &mut [u8], ancho: usize, alto: usize, rango: Rango) -> Vec<Reparto> {
    let l = Lienzo {
        datos: y,
        ancho,
        rango,
    };
    pesos(&l, alto)
}

/// Cuadros en memoria por hilo.
const LOTE: usize = 4;

/// Lee, procesa en paralelo y escribe en el orden de lectura. Nunca hay más de `4 * hilos` elementos en
/// memoria, y la salida no depende del número de hilos. Devuelve cuántos pasaron.
///
/// `leer` puede reutilizar el elemento que recibe y dice si había otro.
pub fn en_orden<T: Send + Default>(
    hilos: usize,
    mut leer: impl FnMut(&mut T) -> Resultado<bool>,
    procesar: impl Fn(&mut T) -> Resultado<()> + Sync,
    mut escribir: impl FnMut(&T) -> Resultado<()>,
) -> Resultado<usize> {
    let hilos = hilos.max(1);
    let mut lote: Vec<T> = (0..LOTE * hilos).map(|_| T::default()).collect();
    let mut total = 0;
    loop {
        let mut n = 0;
        while n < lote.len() && leer(&mut lote[n])? {
            n += 1;
        }
        let v = &mut lote[..n];
        if hilos == 1 {
            v.iter_mut().try_for_each(&procesar)?;
        } else if n > 0 {
            let procesar = &procesar;
            std::thread::scope(|s| {
                let m: Vec<_> = (v.chunks_mut(n.div_ceil(hilos)))
                    .map(|c| s.spawn(move || c.iter_mut().try_for_each(procesar)))
                    .collect();
                m.into_iter()
                    .try_for_each(|m| m.join().expect("un hilo de marcado entró en pánico"))
            })?;
        }
        v.iter().try_for_each(&mut escribir)?;
        total += n;
        if n < lote.len() {
            return Ok(total);
        }
    }
}

/// Marca un clip Y4M entero en streaming. Devuelve el número de cuadros.
pub fn marcar_y4m<R: BufRead, W: Write>(
    entrada: &mut Lector<R>,
    salida: &mut Escritor<W>,
    m: &Marcador,
    hilos: usize,
) -> Resultado<usize> {
    let c = entrada.cabecera().clone();
    en_orden(
        hilos,
        |q: &mut Cuadro| entrada.siguiente(q),
        |q| {
            m.marcar_y(q.y_mut(&c), c.ancho, c.alto, c.rango);
            Ok(())
        },
        |q| salida.escribir(q),
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::capas;

    const C: IdContenido = IdContenido([5; 32]);

    fn llave() -> LlaveCliente {
        LlaveCliente::desde_bytes([8; 32])
    }

    #[test]
    fn rgb_igual_que_el_embebido_de_imagen() {
        for (w, h) in [(256, 256), (101, 77), (640, 48), (7, 9)] {
            let o = image::RgbImage::from_fn(w, h, |x, y| {
                image::Rgb([(x * 3) as u8, (y * 5) as u8, (x * y) as u8])
            });
            let mut m = o.clone();
            Marcador::nuevo(77, &llave(), &C).marcar_rgb(&mut m);
            assert_eq!(m, capas::marcar_rgb(&o, 77, &llave(), &C));
        }
    }

    /// En gris y rango completo, el plano Y recibe la misma huella que una imagen.
    #[test]
    fn y_igual_que_una_imagen_gris() {
        let (w, h) = (200, 120);
        let o = image::RgbImage::from_fn(w, h, |x, y| {
            image::Rgb([(128 + (x * 7 + y * y) % 90) as u8; 3])
        });
        let mut y: Vec<u8> = o.pixels().map(|p| p[0]).collect();
        let m = Marcador::nuevo(3, &llave(), &C);
        m.marcar_y(&mut y, w as usize, h as usize, Rango::Completo);
        let r = capas::marcar_rgb(&o, 3, &llave(), &C);
        let distintos = r.pixels().zip(&y).filter(|(a, b)| a[0].abs_diff(**b) > 0);
        assert!(distintos.count() < 30);
    }

    #[test]
    fn un_error_a_mitad_se_informa() {
        let r = en_orden(
            4,
            |x: &mut u32| {
                *x += 1;
                Ok(true)
            },
            |x| {
                if *x > 3 {
                    return Err(crate::Error::FormatoInvalido("x".into()));
                }
                Ok(())
            },
            |_| Ok(()),
        );
        assert!(r.is_err());
    }
}
