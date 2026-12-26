//! Embebido de video. Lo que depende de la llave, el contenido y el comprador se prepara una vez por clip.

use super::y4m::{Cuadro, Escritor, Lector, Rango};
use crate::{
    acusar,
    carga::{IdContenido, VersionAlgoritmo},
    color, dct,
    espectro::{self, Agrandado, Ensanchado, MOSAICO_BLOQUES},
    llaves::LlaveCliente,
    mascara::{Perfil, Reparto},
    Error, PlanoY, Resultado,
};
use std::io::{BufRead, Write};

/// Tablas de un comprador en un clip. No guarda estado entre cuadros: se puede usar desde varios hilos.
pub struct Marcador {
    version: VersionAlgoritmo,
    ens: Ensanchado,
    bits: Vec<i8>,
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
        Self::con_version(VersionAlgoritmo::ACTUAL, id, llave, contenido)
    }

    /// Las versiones anteriores solo sirven para las pruebas.
    pub(crate) fn con_version(
        version: VersionAlgoritmo,
        id: u16,
        llave: &LlaveCliente,
        contenido: &IdContenido,
    ) -> Self {
        let bits = acusar::palabra_de(version, llave, contenido, id);
        let ens = Ensanchado::de_llave(version, llave, contenido);
        Self {
            version,
            patrones: ens.patrones(&bits),
            ens,
            bits,
        }
    }

    /// Marca un plano Y de 8 bits en el sitio. Si el plano no mide `ancho x alto` no lo toca y devuelve el
    /// error: dejarlo pasar entregaría una copia sin huella.
    pub fn marcar_y(&self, y: &mut [u8], ancho: usize, alto: usize, rango: Rango) -> Resultado<()> {
        if ancho.checked_mul(alto) != Some(y.len()) {
            return Err(Error::Dimensiones(
                "el plano Y no mide ancho por alto".into(),
            ));
        }
        if y.is_empty() {
            return Ok(());
        }
        let l = Lienzo {
            datos: y,
            ancho,
            rango,
        };
        let c = self.version.celda(ancho, alto);
        let pesos = pesos(&l, alto, self.version.perfil(), c);
        if c == 1 {
            self.sumar(l, &pesos);
        } else {
            self.sumar_agrandado(l, &pesos, c);
        }
        Ok(())
    }

    /// Marca un cuadro RGB (secuencias PNG). Da lo mismo que `capas::marcar_rgb`.
    pub fn marcar_rgb(&self, rgb: &mut image::RgbImage) {
        let y = color::luminancia(rgb);
        let c = self.version.celda(y.ancho, y.alto);
        if c > 1 {
            let d = espectro::senal_con_celda(&y, &self.bits, &self.ens, c);
            *rgb = color::sumar_a_luminancia(rgb, &d);
            return;
        }
        let pesos = espectro::pesos_bloque(&y, self.version.perfil(), 1.0);
        let datos: &mut [u8] = rgb;
        let nf = dct::FRECUENCIAS_MEDIAS.len();
        let (w, bw) = (y.ancho, y.ancho / 8);
        for (k, r) in pesos.iter().enumerate() {
            let (bx, by) = (k % bw, k / bw);
            let tb = (by % MOSAICO_BLOQUES) * MOSAICO_BLOQUES + bx % MOSAICO_BLOQUES;
            let p = &self.patrones[tb * nf + r.activos - 1];
            for (f, p) in p.as_chunks::<8>().0.iter().enumerate() {
                let i = 3 * ((by * 8 + f) * w + bx * 8);
                for (px, p) in datos[i..i + 24].as_chunks_mut::<3>().0.iter_mut().zip(p) {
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
        let (lo, hi) = topes(l.rango);
        let bw = l.ancho / 8;
        for (by, fila) in pesos.chunks_exact(bw.max(1)).enumerate() {
            let franja = &mut l.datos[by * 8 * l.ancho..][..8 * l.ancho];
            for (bx, r) in fila.iter().enumerate() {
                let tb = (by % MOSAICO_BLOQUES) * MOSAICO_BLOQUES + bx % MOSAICO_BLOQUES;
                let p = &self.patrones[tb * nf + r.activos - 1];
                let a = r.amplitud * k;
                for (f, p) in p.as_chunks::<8>().0.iter().enumerate() {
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

impl Marcador {
    /// Celdas de varios píxeles: los cosenos se calculan por fila de bloque.
    fn sumar_agrandado(&self, l: Lienzo, pesos: &[Reparto], c: usize) {
        let a = Agrandado::nuevo(&self.ens, &self.bits, c);
        let (_, k) = l.rango.escala();
        let (lo, hi) = topes(l.rango);
        let bw = l.ancho / c / 8;
        for (i, r) in pesos.iter().enumerate() {
            let (bx, by) = (i % bw, i / bw);
            a.bloque(&self.ens, (bx, by), *r, |j, z| {
                let o = (by * 8 * c + j) * l.ancho + bx * 8 * c;
                for (d, z) in l.datos[o..o + z.len()].iter_mut().zip(z) {
                    *d = ((*d as f32 + k * z).clamp(lo, hi) + 0.5) as u8;
                }
            });
        }
    }
}

/// Los valores fuera de rango que ya traía el original no se tocan más de lo necesario.
fn topes(r: Rango) -> (f32, f32) {
    match r {
        Rango::Limitado => (1.0, 254.0),
        Rango::Completo => (0.0, 255.0),
    }
}

/// Reparto de cada bloque completo con el mismo tope de error que en imágenes (`espectro::pesos_bloque`).
/// Con celdas de varios píxeles, la varianza es la de la imagen reducida.
fn pesos(l: &Lienzo, alto: usize, perfil: &Perfil, celda: usize) -> Vec<Reparto> {
    if celda > 1 {
        let y = PlanoY {
            ancho: l.ancho,
            alto,
            datos: l.datos.iter().map(|v| *v as f32).collect(),
        };
        let (negro, k) = l.rango.escala();
        let mut y = espectro::reducir_celda(&y, celda);
        y.datos.iter_mut().for_each(|v| *v = (*v - negro) / k);
        return espectro::pesos_bloque(&y, perfil, 1.0);
    }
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
            for ((b, s), s2) in fila.as_chunks::<8>().0.iter().zip(&mut s).zip(&mut s2) {
                *s += b.iter().map(|v| *v as u32).sum::<u32>();
                *s2 += b.iter().map(|v| *v as u32 * *v as u32).sum::<u32>();
            }
        }
        for (s, s2) in s.iter().zip(&s2) {
            let m = *s as f32 / 64.0;
            let v = (64 * *s2 - *s * *s) as f32 / 4096.0;
            g.push(perfil.reparto(v * f * f, (m - negro) * f));
        }
    }
    espectro::limitar(&mut g, l.datos.len().max(1) as f32, perfil);
    g
}

/// Reparto por bloque de un plano Y. Sirve para medir el parpadeo. Vacío si el plano no mide `ancho x alto`.
pub fn pesos_y(y: &mut [u8], ancho: usize, alto: usize, rango: Rango) -> Vec<Reparto> {
    if y.is_empty() || ancho.checked_mul(alto) != Some(y.len()) {
        return Vec::new();
    }
    let l = Lienzo {
        datos: y,
        ancho,
        rango,
    };
    let v = VersionAlgoritmo::ACTUAL;
    pesos(&l, alto, v.perfil(), v.celda(ancho, alto))
}

/// Hilos que se usan como mucho.
const HILOS_MAXIMOS: usize = 256;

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
    // La salida no depende del número de hilos, así que un pedido absurdo se recorta.
    let hilos = hilos.clamp(1, HILOS_MAXIMOS);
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
        |q| m.marcar_y(q.y_mut(&c), c.ancho, c.alto, c.rango),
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
        m.marcar_y(&mut y, w as usize, h as usize, Rango::Completo)
            .unwrap();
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
