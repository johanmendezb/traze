//! Espectro ensanchado: cada bit de la carga se reparte con una secuencia ±1 sembrada por la llave
//! sobre muchos coeficientes de frecuencia media; la carga se repite en un mosaico periódico.
//!
//! El mosaico mide `MOSAICO_BLOQUES x MOSAICO_BLOQUES` bloques de 8x8. Cada ranura (bloque del
//! mosaico, frecuencia media) tiene asignada una posición de la carga (`chip`) y un signo, ambos
//! sembrados por la llave. Las ranuras se reparten de forma equilibrada: cada posición de la carga
//! aparece el mismo número de veces en cada mosaico, en lugares dispersos. Además, las ranuras que
//! se activan primero en bloques planos (ver `mascara::activos`) reciben posiciones de la carga en
//! ciclos completos, así que una imagen toda plana, con un coeficiente activo por bloque, sigue
//! cubriendo todas las posiciones.
//!
//! Embebido y correlación son lineales en el dominio DCT, así que el embebido precalcula, para cada
//! bloque del mosaico y cada número de coeficientes activos, el patrón de 64 píxeles de amplitud
//! unitaria y solo lo escala por la máscara del bloque. Es matemáticamente igual a transformar,
//! sumar y antitransformar, y mucho más rápido.

use crate::{dct, llaves::LlaveCliente, mascara, mascara::Reparto, PlanoY};

pub const MOSAICO_BLOQUES: usize = 32;
/// Contenido fijo de H1 para la derivación (la carga de H3 lo hará depender del archivo).
pub const CONTENIDO_H1: u64 = 0;
/// Error cuadrático medio máximo de la huella en Y (PSNR de 41,5 dB).
pub const MSE_MAXIMO: f32 = 65025.0 / 14125.4;

/// Tabla de ensanchado de un mosaico.
pub struct Ensanchado {
    pub n_bits: usize,
    /// Por ranura `bloque_mosaico * nf + f`: posición de la carga.
    pub chip: Vec<u32>,
    /// Por ranura: signo ±1.
    pub signo: Vec<f32>,
}

impl Ensanchado {
    pub fn desde_llave(llave: &LlaveCliente, n_bits: usize) -> Self {
        assert!(n_bits > 0);
        let nf = dct::FRECUENCIAS_MEDIAS.len();
        let ranuras = MOSAICO_BLOQUES * MOSAICO_BLOQUES * nf;
        let mut rng = crate::rng::Rng::con_semilla(llave.derivar("ensanchado", CONTENIDO_H1));
        // Orden de prioridad: primero la ranura que un bloque plano activa (rango 0), luego las
        // otras dos de paso bajo y al final el resto; dentro de cada rango, al azar.
        let mut orden: Vec<(u32, u64, usize)> = (0..ranuras)
            .map(|s| {
                let (tb, f) = (s / nf, s % nf);
                let rango = if f < 3 { (f + 3 - tb % 3) % 3 } else { 3 } as u32;
                (rango, rng.siguiente(), s)
            })
            .collect();
        orden.sort_unstable();
        let mut perm: Vec<u32> = (0..n_bits as u32).collect();
        for i in (1..n_bits).rev() {
            let j = (rng.siguiente() % (i as u64 + 1)) as usize;
            perm.swap(i, j);
        }
        let mut chip = vec![0u32; ranuras];
        for (i, &(_, _, s)) in orden.iter().enumerate() {
            chip[s] = perm[i % n_bits];
        }
        let signo = (0..ranuras).map(|_| rng.signo()).collect();
        Self {
            n_bits,
            chip,
            signo,
        }
    }

    /// Patrón de píxeles de amplitud unitaria por coeficiente para cada bloque del mosaico y cada
    /// número de activos: índice `tb * nf + (activos - 1)`.
    fn patrones(&self, bits: &[i8]) -> Vec<[f32; 64]> {
        let nf = dct::FRECUENCIAS_MEDIAS.len();
        let bases: Vec<dct::Bloque> = dct::FRECUENCIAS_MEDIAS
            .iter()
            .map(|&k| dct::base(k))
            .collect();
        let mut out = Vec::with_capacity(MOSAICO_BLOQUES * MOSAICO_BLOQUES * nf);
        for tb in 0..MOSAICO_BLOQUES * MOSAICO_BLOQUES {
            for n in 1..=nf {
                let mut p = [0f32; 64];
                for f in mascara::activos(tb, n) {
                    let s = tb * nf + f;
                    let v = self.signo[s] * bits[self.chip[s] as usize] as f32;
                    for i in 0..64 {
                        p[i] += v * bases[f][i];
                    }
                }
                out.push(p);
            }
        }
        out
    }
}

#[inline]
fn indice_mosaico(bx: usize, by: usize) -> usize {
    (by % MOSAICO_BLOQUES) * MOSAICO_BLOQUES + (bx % MOSAICO_BLOQUES)
}

/// Media y varianza de un bloque 8x8 con esquina en `(x0, y0)`.
fn estadisticas(y: &PlanoY, x0: usize, y0: usize) -> (f32, f32) {
    let (mut s, mut s2) = (0f32, 0f32);
    for fy in 0..8 {
        let fila = &y.datos[(y0 + fy) * y.ancho + x0..(y0 + fy) * y.ancho + x0 + 8];
        for &v in fila {
            s += v;
            s2 += v * v;
        }
    }
    let m = s / 64.0;
    (m, (s2 / 64.0 - m * m).max(0.0))
}

/// Reparto de cada bloque completo (orden de fila de bloques), con la amplitud ya limitada para
/// que el PSNR de la huella no baje de 41,5 dB. El detector informado lo usa como peso.
pub fn pesos_bloque(y: &PlanoY, fuerza: f32) -> Vec<Reparto> {
    let (bw, bh) = (y.ancho / 8, y.alto / 8);
    let mut g = Vec::with_capacity(bw * bh);
    for by in 0..bh {
        for bx in 0..bw {
            let (m, v) = estadisticas(y, bx * 8, by * 8);
            let mut r = mascara::reparto(v, m);
            r.amplitud *= fuerza;
            g.push(r);
        }
    }
    let pixeles = (y.ancho * y.alto).max(1) as f32;
    let mse = g
        .iter()
        .map(|r| r.amplitud * r.amplitud * r.activos as f32)
        .sum::<f32>()
        / pixeles;
    if mse > MSE_MAXIMO {
        let f = (MSE_MAXIMO / mse).sqrt();
        for r in g.iter_mut() {
            r.amplitud *= f;
        }
    }
    g
}

/// Señal de la huella (plano a sumar a Y), ya modulada por la máscara.
pub fn senal(y: &PlanoY, bits: &[i8], llave: &LlaveCliente, fuerza: f32) -> PlanoY {
    let ens = Ensanchado::desde_llave(llave, bits.len());
    let pat = ens.patrones(bits);
    let g = pesos_bloque(y, fuerza);
    let bw = y.ancho / 8;
    let nf = dct::FRECUENCIAS_MEDIAS.len();
    let mut d = PlanoY::nuevo(y.ancho, y.alto);
    for by in 0..y.alto / 8 {
        for bx in 0..bw {
            let r = g[by * bw + bx];
            let a = r.amplitud;
            let p = &pat[indice_mosaico(bx, by) * nf + r.activos - 1];
            for fy in 0..8 {
                let o = (by * 8 + fy) * y.ancho + bx * 8;
                for (dst, v) in d.datos[o..o + 8].iter_mut().zip(&p[fy * 8..fy * 8 + 8]) {
                    *dst = a * v;
                }
            }
        }
    }
    d
}

/// Suma la señal de los bits (±1) sobre la Y, ya modulada por la máscara.
pub fn embeber(y: &mut PlanoY, bits: &[i8], llave: &LlaveCliente, fuerza: f32) {
    let d = senal(y, bits, llave, fuerza);
    for (a, b) in y.datos.iter_mut().zip(&d.datos) {
        *a += b;
    }
}

/// Correlación suave por bit (sin decidir) con el reparto de cada bloque como peso (sin reparto,
/// todas las frecuencias con peso 1). Los bloques con algún valor no finito (zonas que el recorte
/// dejó sin datos) se saltan.
pub fn correlar_ponderado(
    y: &PlanoY,
    pesos: Option<&[Reparto]>,
    n_bits: usize,
    llave: &LlaveCliente,
) -> Vec<f32> {
    let ens = Ensanchado::desde_llave(llave, n_bits);
    let nf = dct::FRECUENCIAS_MEDIAS.len();
    let bases: Vec<dct::Bloque> = dct::FRECUENCIAS_MEDIAS
        .iter()
        .map(|&k| dct::base(k))
        .collect();
    let bw = y.ancho / 8;
    let mut r = vec![0f32; n_bits];
    let mut blq = [0f32; 64];
    for by in 0..y.alto / 8 {
        'bloques: for bx in 0..bw {
            for fy in 0..8 {
                let o = (by * 8 + fy) * y.ancho + bx * 8;
                for fx in 0..8 {
                    let v = y.datos[o + fx];
                    if !v.is_finite() {
                        continue 'bloques;
                    }
                    blq[fy * 8 + fx] = v;
                }
            }
            let rep = pesos.map_or(
                Reparto {
                    amplitud: 1.0,
                    activos: nf,
                },
                |p| p[by * bw + bx],
            );
            let tb = indice_mosaico(bx, by);
            let mut sumar = |f: usize| {
                let c: f32 = blq.iter().zip(bases[f].iter()).map(|(x, z)| x * z).sum();
                let s = tb * nf + f;
                r[ens.chip[s] as usize] += ens.signo[s] * rep.amplitud * c;
            };
            if pesos.is_some() {
                mascara::activos(tb, rep.activos).for_each(&mut sumar);
            } else {
                (0..nf).for_each(&mut sumar);
            }
        }
    }
    r
}

/// Correlación suave por bit (sin decidir): entrada de la decodificación suave y de Tardos.
pub fn correlar(y: &PlanoY, n_bits: usize, llave: &LlaveCliente) -> Vec<f32> {
    correlar_ponderado(y, None, n_bits, llave)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::rng::Rng;

    fn llave(s: u64) -> LlaveCliente {
        let mut r = Rng::con_semilla(s);
        let mut b = [0u8; 32];
        for v in b.iter_mut() {
            *v = r.siguiente() as u8;
        }
        LlaveCliente::desde_bytes(b)
    }

    fn plano_ruido(w: usize, h: usize, s: u64) -> PlanoY {
        let mut r = Rng::con_semilla(s);
        let mut y = PlanoY::nuevo(w, h);
        for v in y.datos.iter_mut() {
            *v = 60.0 + r.uniforme() as f32 * 120.0;
        }
        y
    }

    #[test]
    fn plano_cubre_todas_las_posiciones() {
        let y = PlanoY {
            ancho: 256,
            alto: 256,
            datos: vec![128.0; 256 * 256],
        };
        let pesos = pesos_bloque(&y, 1.0);
        assert!(pesos.iter().all(|r| r.activos == 1));
        let bits = vec![1i8; 512];
        let d = senal(&y, &bits, &llave(12), 1.0);
        let c = correlar_ponderado(&d, Some(&pesos), 512, &llave(12));
        assert!(c.iter().all(|v| *v > 0.0));
    }

    #[test]
    fn ranuras_equilibradas() {
        let e = Ensanchado::desde_llave(&llave(1), 512);
        let mut cuenta = vec![0; 512];
        for &c in &e.chip {
            cuenta[c as usize] += 1;
        }
        assert!(cuenta.iter().all(|&c| c == cuenta[0]));
    }

    #[test]
    fn senal_igual_a_embebido_en_dct() {
        let y = plano_ruido(32, 16, 2);
        let k = llave(3);
        let bits: Vec<i8> = (0..512).map(|i| if i % 3 == 0 { 1 } else { -1 }).collect();
        let d = senal(&y, &bits, &k, 1.0);
        let ens = Ensanchado::desde_llave(&k, 512);
        let g = pesos_bloque(&y, 1.0);
        let nf = dct::FRECUENCIAS_MEDIAS.len();
        for by in 0..2 {
            for bx in 0..4 {
                let tb = indice_mosaico(bx, by);
                let mut co = [0f32; 64];
                let yb: Vec<f32> = (0..64)
                    .map(|i| y.datos[(by * 8 + i / 8) * 32 + bx * 8 + i % 8])
                    .collect();
                let gan = mascara::ganancias(&dct::directa(&yb.try_into().unwrap()), tb);
                let rep = g[by * 4 + bx];
                for (f, &kk) in dct::FRECUENCIAS_MEDIAS.iter().enumerate() {
                    let s = tb * nf + f;
                    // `ganancias` da la forma; `pesos_bloque` añade el límite de PSNR.
                    let a = if gan[kk] > 0.0 { rep.amplitud } else { 0.0 };
                    co[kk] = a * ens.signo[s] * bits[ens.chip[s] as usize] as f32;
                }
                let px = dct::inversa(&co);
                for fy in 0..8 {
                    for fx in 0..8 {
                        let a = d.datos[(by * 8 + fy) * 32 + bx * 8 + fx];
                        assert!((a - px[fy * 8 + fx]).abs() < 1e-3);
                    }
                }
            }
        }
    }

    #[test]
    fn correlacion_recupera_signos() {
        let y = plano_ruido(256, 256, 4);
        let k = llave(5);
        let mut r = Rng::con_semilla(6);
        let bits: Vec<i8> = (0..512).map(|_| r.signo() as i8).collect();
        let d = senal(&y, &bits, &k, 1.0);
        let c = correlar_ponderado(&d, Some(&pesos_bloque(&y, 1.0)), 512, &k);
        for (b, v) in bits.iter().zip(&c) {
            assert_eq!(*b as f32 * v.signum(), 1.0);
        }
    }

    #[test]
    fn otra_llave_no_correla() {
        let y = plano_ruido(128, 128, 7);
        let bits = vec![1i8; 512];
        let d = senal(&y, &bits, &llave(8), 1.0);
        let c = correlar(&d, 512, &llave(9));
        let positivos = c.iter().filter(|v| **v > 0.0).count();
        assert!((180..=332).contains(&positivos), "{positivos}");
    }

    #[test]
    fn respeta_mse_maximo() {
        let mut y = plano_ruido(64, 64, 10);
        for v in y.datos.iter_mut() {
            *v = (*v - 120.0) * 3.0 + 128.0;
        }
        let d = senal(&y, &vec![1i8; 512], &llave(11), 10.0);
        let mse = d.datos.iter().map(|v| v * v).sum::<f32>() / d.datos.len() as f32;
        assert!(mse <= MSE_MAXIMO * 1.01, "{mse}");
    }
}
