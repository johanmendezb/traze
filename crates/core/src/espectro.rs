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

use crate::{
    acusar::{self, Decodificador},
    carga::{IdContenido, VersionAlgoritmo},
    dct, ecc,
    llaves::{LlaveCliente, Proposito},
    mascara,
    mascara::Reparto,
    plantilla::{Plantilla, TESELA_BLOQUES},
    rng::Rng,
    PlanoY,
};

pub const MOSAICO_BLOQUES: usize = 32;
/// Error cuadrático medio máximo de la huella en Y (PSNR de 41,5 dB).
pub const MSE_MAXIMO: f32 = 65025.0 / 14125.4;

/// Tabla de ensanchado de un mosaico.
pub struct Ensanchado {
    pub n_bits: usize,
    /// Por ranura `bloque_mosaico * nf + f`: posición de la carga.
    pub chip: Vec<u32>,
    /// Por ranura: signo ±1.
    pub signo: Vec<f32>,
    /// Lleva plantilla y activa las frecuencias en el orden de la versión 2.
    con_plantilla: bool,
}

impl Ensanchado {
    /// Tabla de una versión para una llave y un contenido: una derivación por propósito e imagen.
    pub fn de_llave(v: VersionAlgoritmo, llave: &LlaveCliente, c: &IdContenido) -> Self {
        let rng = llave.rng(v, c, Proposito::Espectro);
        match v {
            VersionAlgoritmo::V1 => Self::nuevo(rng, ecc::LONGITUD),
            VersionAlgoritmo::V2 => {
                Self::con_plantilla(rng, ecc::LONGITUD, &Plantilla::de_llave(llave))
            }
            VersionAlgoritmo::V3 => {
                Self::con_plantilla(rng, acusar::LONGITUD, &Plantilla::de_llave(llave))
            }
        }
    }

    /// Versión 1. `rng` sale de `LlaveCliente::rng` con el propósito `Espectro`.
    pub fn nuevo(rng: Rng, n_bits: usize) -> Self {
        Self::armar(rng, n_bits, None)
    }

    /// Versiones 2 y 3: los bloques de la plantilla llevan sus signos fijos y no gastan carga.
    pub fn con_plantilla(rng: Rng, n_bits: usize, p: &Plantilla) -> Self {
        Self::armar(rng, n_bits, Some(p))
    }

    fn armar(mut rng: Rng, n_bits: usize, plantilla: Option<&Plantilla>) -> Self {
        assert!(n_bits > 0);
        let nf = dct::FRECUENCIAS_MEDIAS.len();
        let ranuras = MOSAICO_BLOQUES * MOSAICO_BLOQUES * nf;
        // Orden de prioridad: primero la ranura que un bloque plano activa (rango 0), luego las
        // otras dos de paso bajo y al final el resto; dentro de cada rango, al azar.
        let mut orden: Vec<(u32, u64, usize)> = (0..ranuras)
            .map(|s| {
                let (tb, f) = (s / nf, s % nf);
                let rango = match plantilla {
                    None if f < 3 => (f + 3 - tb % 3) % 3,
                    None => 3,
                    Some(_) => mascara::orden_v2(indice_tesela(tb))
                        .position(|g| g == f)
                        .unwrap_or(nf),
                };
                (rango as u32, rng.siguiente(), s)
            })
            .collect();
        orden.sort_unstable();
        let mut perm: Vec<u32> = (0..n_bits as u32).collect();
        for i in (1..n_bits).rev() {
            let j = (rng.siguiente() % (i as u64 + 1)) as usize;
            perm.swap(i, j);
        }
        let mut signo: Vec<f32> = Vec::new();
        let mut chip = vec![n_bits as u32; ranuras];
        let mut i = 0;
        for &(_, _, s) in &orden {
            if plantilla.is_some_and(|p| p.es_piloto(indice_tesela(s / nf))) {
                continue;
            }
            chip[s] = perm[i % n_bits];
            i += 1;
        }
        signo.extend((0..ranuras).map(|_| rng.signo()));
        if let Some(p) = plantilla {
            for s in (0..ranuras).filter(|s| chip[*s] == n_bits as u32) {
                signo[s] = p.signo(indice_tesela(s / nf), s % nf);
            }
        }
        Self {
            n_bits,
            chip,
            signo,
            con_plantilla: plantilla.is_some(),
        }
    }

    /// Frecuencias activas del bloque `tb` del mosaico cuando la máscara pide `n`.
    #[inline]
    pub fn activos(&self, tb: usize, n: usize) -> impl Iterator<Item = usize> {
        let v2 = self.con_plantilla;
        let t = if v2 { indice_tesela(tb) } else { tb };
        (0..n).map(move |j| {
            if v2 {
                mascara::frecuencia_v2(t, j)
            } else {
                mascara::frecuencia_v1(t, n, j)
            }
        })
    }

    /// Patrón de píxeles de amplitud unitaria por coeficiente para cada bloque del mosaico y cada
    /// número de activos: índice `tb * nf + (activos - 1)`.
    pub(crate) fn patrones(&self, bits: &[i8]) -> Vec<[f32; 64]> {
        let nf = dct::FRECUENCIAS_MEDIAS.len();
        let bases: Vec<dct::Bloque> = dct::FRECUENCIAS_MEDIAS
            .iter()
            .map(|&k| dct::base(k))
            .collect();
        let mut out = Vec::with_capacity(MOSAICO_BLOQUES * MOSAICO_BLOQUES * nf);
        for tb in 0..MOSAICO_BLOQUES * MOSAICO_BLOQUES {
            for n in 1..=nf {
                let mut p = [0f32; 64];
                for f in self.activos(tb, n) {
                    let s = tb * nf + f;
                    // Las ranuras de la plantilla llevan solo su signo.
                    let bit = bits.get(self.chip[s] as usize).map_or(1.0, |b| *b as f32);
                    let v = self.signo[s] * bit;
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

/// Posición dentro de la tesela de la plantilla del bloque `tb` del mosaico.
#[inline]
pub fn indice_tesela(tb: usize) -> usize {
    (tb / MOSAICO_BLOQUES % TESELA_BLOQUES) * TESELA_BLOQUES + tb % TESELA_BLOQUES
}

#[inline]
fn indice_mosaico(bx: usize, by: usize) -> usize {
    (by % MOSAICO_BLOQUES) * MOSAICO_BLOQUES + (bx % MOSAICO_BLOQUES)
}

/// Media y varianza de un bloque 8x8 con esquina en `(x0, y0)`.
pub(crate) fn estadisticas(y: &PlanoY, x0: usize, y0: usize) -> (f32, f32) {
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
pub fn senal(y: &PlanoY, bits: &[i8], ens: &Ensanchado, fuerza: f32) -> PlanoY {
    assert_eq!(bits.len(), ens.n_bits);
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

/// Producto escalar en 8 carriles: orden de suma fijo (mismo resultado en toda máquina) y apto
/// para que el compilador use SIMD.
#[inline]
pub(crate) fn punto(a: &[f32; 64], b: &[f32; 64]) -> f32 {
    let mut s = [0f32; 8];
    for (x, y) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
        for i in 0..8 {
            s[i] += x[i] * y[i];
        }
    }
    s.iter().sum()
}

pub(crate) fn leer_bloque(y: &PlanoY, x0: usize, y0: usize) -> [f32; 64] {
    let mut b = [0f32; 64];
    for (fy, fila) in b.chunks_exact_mut(8).enumerate() {
        let o = (y0 + fy) * y.ancho + x0;
        fila.copy_from_slice(&y.datos[o..o + 8]);
    }
    b
}

/// Bloques por lado que usa la búsqueda de desplazamiento (cuatro mosaicos).
const VENTANA_BLOQUES: usize = 64;

/// Correlación suave de una copia contra la rejilla del original.
pub struct Correlador {
    ens: Ensanchado,
    bases: Vec<dct::Bloque>,
}

impl Correlador {
    pub fn nuevo(ens: Ensanchado) -> Self {
        let bases = dct::FRECUENCIAS_MEDIAS
            .iter()
            .map(|&k| dct::base(k))
            .collect();
        Self { ens, bases }
    }

    /// Correlación con signo por posición de la carga, sin decidir. `residuo` cubre el rectángulo
    /// del original con esquina en `(dx, dy)`; solo cuentan los bloques del original que quedan
    /// enteros dentro. `pesos` es el reparto de cada bloque del original (filtro adaptado) y
    /// `ancho` el del original en píxeles.
    pub fn suaves(
        &self,
        residuo: &PlanoY,
        dx: usize,
        dy: usize,
        pesos: &[Reparto],
        ancho: usize,
    ) -> Vec<f32> {
        let nf = self.bases.len();
        let bw = ancho / 8;
        let bh = pesos.len() / bw.max(1);
        let mut r = vec![0f32; self.ens.n_bits];
        for by in dy.div_ceil(8)..bh.min((dy + residuo.alto) / 8) {
            for bx in dx.div_ceil(8)..bw.min((dx + residuo.ancho) / 8) {
                let b = leer_bloque(residuo, bx * 8 - dx, by * 8 - dy);
                let rep = pesos[by * bw + bx];
                let tb = indice_mosaico(bx, by);
                for f in self.ens.activos(tb, rep.activos) {
                    let s = tb * nf + f;
                    let Some(r) = r.get_mut(self.ens.chip[s] as usize) else {
                        continue; // plantilla
                    };
                    *r += self.ens.signo[s] * rep.amplitud * punto(&b, &self.bases[f]);
                }
            }
        }
        r
    }

    /// Coeficientes medios de los bloques de `y` con esquina en `(x0 + 8 i, y0 + 8 j)`.
    fn coeficientes(&self, y: &PlanoY, x0: usize, y0: usize, nx: usize, ny: usize) -> Vec<f32> {
        let mut out = Vec::with_capacity(nx * ny * self.bases.len());
        for j in 0..ny {
            for i in 0..nx {
                let b = leer_bloque(y, x0 + 8 * i, y0 + 8 * j);
                out.extend(self.bases.iter().map(|c| punto(&b, c)));
            }
        }
        out
    }

    /// Puntaje máximo de cada desplazamiento de una copia sin escala, sobre una ventana central.
    /// Usa que la DCT es lineal: transforma la copia una vez por cada una de las 64 fases de la
    /// rejilla de 8x8, y cada desplazamiento solo reindexa.
    pub fn explorar(
        &self,
        copia: &PlanoY,
        original: &PlanoY,
        pesos: &[Reparto],
        desplazamientos: &[(usize, usize)],
        codigo: &Decodificador,
    ) -> Vec<f64> {
        let nf = self.bases.len();
        let (bw, bh) = (original.ancho / 8, original.alto / 8);
        let ventana = |lo: usize, hi: usize, largo: usize, tope: usize| {
            let centro = ((lo + hi) / 2 + largo / 2) / 8;
            let a = centro.saturating_sub(VENTANA_BLOQUES / 2);
            (a, (a + VENTANA_BLOQUES).min(tope))
        };
        let rango = |f: fn(&(usize, usize)) -> usize| {
            let it = desplazamientos.iter().map(f);
            (it.clone().min().unwrap_or(0), it.max().unwrap_or(0))
        };
        let (dx0, dx1) = rango(|d| d.0);
        let (dy0, dy1) = rango(|d| d.1);
        let (bx0, bx1) = ventana(dx0, dx1, copia.ancho, bw);
        let (by0, by1) = ventana(dy0, dy1, copia.alto, bh);
        if bx0 >= bx1 || by0 >= by1 {
            return vec![0.0; desplazamientos.len()];
        }
        let (vx, vy) = (bx1 - bx0, by1 - by0);
        let ref_ = self.coeficientes(original, bx0 * 8, by0 * 8, vx, vy);
        let mut por_fase: Vec<Vec<usize>> = vec![Vec::new(); 64];
        for (i, d) in desplazamientos.iter().enumerate() {
            por_fase[((8 - d.1 % 8) % 8) * 8 + (8 - d.0 % 8) % 8].push(i);
        }
        let mut out = vec![0f64; desplazamientos.len()];
        for (fase, lista) in por_fase.iter().enumerate() {
            let (px, py) = (fase % 8, fase / 8);
            if lista.is_empty() || copia.ancho < px + 8 || copia.alto < py + 8 {
                continue;
            }
            // Bloques de la copia que algún desplazamiento de la lista puede necesitar.
            let tramo = |b0: usize, b1: usize, d0: usize, d1: usize, p: usize, largo: usize| {
                let a = (b0 * 8).saturating_sub(d1).saturating_sub(p) / 8;
                let z = ((b1 * 8).saturating_sub(d0) / 8 + 1).min((largo - p) / 8);
                (a, z.max(a))
            };
            let (cx0, cx1) = tramo(bx0, bx1, dx0, dx1, px, copia.ancho);
            let (cy0, cy1) = tramo(by0, by1, dy0, dy1, py, copia.alto);
            let (nx, ny) = (cx1 - cx0, cy1 - cy0);
            let t = self.coeficientes(copia, px + 8 * cx0, py + 8 * cy0, nx, ny);
            for &i in lista {
                let (dx, dy) = desplazamientos[i];
                let mut r = vec![0f32; self.ens.n_bits];
                for by in by0.max(dy.div_ceil(8))..by1 {
                    let j = (by * 8 - dy) / 8;
                    if j < cy0 || j >= cy1 {
                        continue;
                    }
                    for bx in bx0.max(dx.div_ceil(8))..bx1 {
                        let k = (bx * 8 - dx) / 8;
                        if k < cx0 || k >= cx1 {
                            continue;
                        }
                        let c = &t[((j - cy0) * nx + k - cx0) * nf..][..nf];
                        let o = &ref_[((by - by0) * vx + bx - bx0) * nf..][..nf];
                        let rep = pesos[by * bw + bx];
                        let tb = indice_mosaico(bx, by);
                        for f in self.ens.activos(tb, rep.activos) {
                            let s = tb * nf + f;
                            let Some(r) = r.get_mut(self.ens.chip[s] as usize) else {
                                continue;
                            };
                            *r += self.ens.signo[s] * rep.amplitud * (c[f] - o[f]);
                        }
                    }
                }
                out[i] = codigo
                    .puntajes(&r)
                    .map_or(0.0, |p| p.into_iter().fold(0.0, f64::max));
            }
        }
        out
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ens(s: u64) -> Ensanchado {
        Ensanchado::nuevo(Rng::con_semilla(s), 512)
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
        let d = senal(&y, &[1i8; 512], &ens(12), 1.0);
        let c = Correlador::nuevo(ens(12)).suaves(&d, 0, 0, &pesos, 256);
        assert!(c.iter().all(|v| *v > 0.0));
    }

    #[test]
    fn ranuras_equilibradas_y_orden_por_llave() {
        let e = ens(1);
        let mut cuenta = vec![0; 512];
        for &c in &e.chip {
            cuenta[c as usize] += 1;
        }
        assert!(cuenta.iter().all(|&c| c == cuenta[0]));
        assert_ne!(e.chip, ens(2).chip);
    }

    #[test]
    fn mosaico_se_repite_cada_32_bloques() {
        let y = PlanoY {
            ancho: 520,
            alto: 264,
            datos: vec![128.0; 520 * 264],
        };
        let d = senal(&y, &ecc::codificar_valor(77), &ens(3), 1.0);
        for i in 0..8 * 520 {
            if i % 520 < 264 {
                assert_eq!(d.datos[i], d.datos[i + 256]);
                assert_eq!(d.datos[i], d.datos[i + 256 * 520]);
            }
        }
    }

    #[test]
    fn senal_igual_a_embebido_en_dct() {
        let y = plano_ruido(32, 16, 2);
        let bits: Vec<i8> = (0..512).map(|i| if i % 3 == 0 { 1 } else { -1 }).collect();
        let ens = ens(3);
        let d = senal(&y, &bits, &ens, 1.0);
        let g = pesos_bloque(&y, 1.0);
        let nf = dct::FRECUENCIAS_MEDIAS.len();
        for by in 0..2 {
            for bx in 0..4 {
                let tb = indice_mosaico(bx, by);
                let mut co = [0f32; 64];
                let gan = mascara::ganancias(&dct::directa(&leer_bloque(&y, bx * 8, by * 8)), tb);
                let rep = g[by * 4 + bx];
                for (f, &kk) in dct::FRECUENCIAS_MEDIAS.iter().enumerate() {
                    let s = tb * nf + f;
                    // `ganancias` da la forma; `pesos_bloque` añade el límite de PSNR.
                    let a = if gan[kk] > 0.0 { rep.amplitud } else { 0.0 };
                    co[kk] = a * ens.signo[s] * bits[ens.chip[s] as usize] as f32;
                }
                let px = dct::inversa(&co);
                for (a, b) in leer_bloque(&d, bx * 8, by * 8).iter().zip(&px) {
                    assert!((a - b).abs() < 1e-3);
                }
            }
        }
    }

    #[test]
    fn correlacion_recupera_signos() {
        let y = plano_ruido(256, 256, 4);
        let mut r = Rng::con_semilla(6);
        let bits: Vec<i8> = (0..512).map(|_| r.signo() as i8).collect();
        let d = senal(&y, &bits, &ens(5), 1.0);
        let p = pesos_bloque(&y, 1.0);
        let c = Correlador::nuevo(ens(5)).suaves(&d, 0, 0, &p, 256);
        assert!(bits.iter().zip(&c).all(|(b, v)| *b as f32 * v > 0.0));
        let otra = Correlador::nuevo(ens(9)).suaves(&d, 0, 0, &p, 256);
        let n = bits
            .iter()
            .zip(&otra)
            .filter(|(b, v)| **b as f32 * **v > 0.0)
            .count();
        assert!((180..=332).contains(&n), "{n}");
    }

    /// La búsqueda rápida por fases da lo mismo que restar y correlacionar en píxeles.
    #[test]
    fn explorar_igual_a_suaves() {
        let o = plano_ruido(120, 104, 20);
        let mut m = o.clone();
        let d = senal(&o, &ecc::codificar_valor(700), &ens(21), 1.0);
        m.datos.iter_mut().zip(&d.datos).for_each(|(a, b)| *a += b);
        let p = pesos_bloque(&o, 1.0);
        let copia = m.recorte(11, 6, 90, 80);
        let c = Correlador::nuevo(ens(21));
        let des: Vec<(usize, usize)> = (0..=24)
            .flat_map(|y| (0..=30).map(move |x| (x, y)))
            .collect();
        let v = c.explorar(&copia, &o, &p, &des, &Decodificador::Corrector);
        for (d, u) in des.iter().zip(&v) {
            let mut res = copia.clone();
            let r = o.recorte(d.0, d.1, 90, 80);
            res.datos
                .iter_mut()
                .zip(&r.datos)
                .for_each(|(a, b)| *a -= b);
            let e = ecc::decodificar_ml(&c.suaves(&res, d.0, d.1, &p, 120)).unwrap();
            assert!(
                (e.puntaje_sigma - u).abs() < 1e-2,
                "{d:?}: {} {u}",
                e.puntaje_sigma
            );
        }
        let mejor = (0..v.len()).max_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap();
        assert_eq!(des[mejor], (11, 6));
    }

    #[test]
    fn respeta_mse_maximo() {
        let mut y = plano_ruido(64, 64, 10);
        for v in y.datos.iter_mut() {
            *v = (*v - 120.0) * 3.0 + 128.0;
        }
        let d = senal(&y, &[1i8; 512], &ens(11), 10.0);
        let mse = d.datos.iter().map(|v| v * v).sum::<f32>() / d.datos.len() as f32;
        assert!(mse <= MSE_MAXIMO * 1.01, "{mse}");
    }
}
