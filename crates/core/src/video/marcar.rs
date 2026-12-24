//! Embebido de video. Lo que depende de la llave, el contenido y el comprador se prepara una vez por clip.

use super::y4m::Rango;
use crate::{
    acusar,
    carga::{IdContenido, VersionAlgoritmo},
    dct,
    espectro::{Ensanchado, MOSAICO_BLOQUES, MSE_MAXIMO},
    llaves::LlaveCliente,
    mascara::{self, Reparto},
};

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
