//! Modo ciego: recupera la geometría de una copia sin el original (DEC-006, DEC-028).
//!
//! 1. Se blanquea una ventana de la copia, en el espacio y en frecuencia, para que la escena pese
//!    poco frente a la huella.
//! 2. La magnitud de su DFT pasa a log-polar y se compara con los picos de la plantilla en todas las
//!    escalas y rotaciones (y con algunas deformaciones y volteos).
//! 3. Cada geometría candidata endereza la ventana y la pliega módulo 64 píxeles: si es correcta,
//!    las repeticiones del mosaico se suman y la correlación con la plantilla da la posición.
//! 4. El mismo pliegue por zonas mide cuánto se desvía cada una y afina la transformación completa.
//!
//! Nada de esto usa el contenido ni la semilla de la carga: los signos que después acusan a un
//! comprador son independientes de la geometría elegida.

use crate::{
    afin::{bicubica, Afin},
    dct,
    espectro::{indice_tesela, punto, Ensanchado, MOSAICO_BLOQUES as M},
    fft::{Complejo, Fft2d},
    logpolar::LogPolar,
    mascara,
    plantilla::{Pico, Plantilla, TESELA, TESELA_BLOQUES},
    PlanoY,
};

/// Parámetros de la búsqueda, elegidos en la bitácora de E8 con semillas de calibración.
#[derive(Clone, Debug)]
pub struct Parametros {
    pub picos: usize,
    pub angulos: usize,
    pub paso_ln: f64,
    pub candidatas: usize,
    pub ventana: usize,
}

impl Default for Parametros {
    fn default() -> Self {
        Self {
            picos: 250,
            angulos: 360,
            paso_ln: 0.01,
            candidatas: 40,
            ventana: 340,
        }
    }
}

/// Transformaciones que se afinan y se prueban por ventana.
pub const FINALISTAS: usize = 4;
/// Correlación de fase con la que se deja de verificar candidatas: en la bitácora de E8 ninguna
/// geometría equivocada pasó de 9,6.
const FASE_SEGURA: f64 = 12.0;
/// Lado mínimo de una ventana.
pub const LADO_MINIMO: usize = 32;

/// Tope de la potencia relativa de una frecuencia: por encima es escena, no huella.
const TOPE: f32 = 12.0;
/// El mismo tope en el mapa donde se buscan los picos.
const TOPE_MAGNITUD: f32 = 6.0;
/// Fracción de cada lado de la ventana que se atenúa por cada borde.
const BORDE_SUAVE: f64 = 0.1;
/// Radios, en píxeles, de la tendencia que se resta y de la energía local.
const RADIO_TENDENCIA: usize = 4;
const RADIO_ENERGIA: usize = 5;
/// Diferencia con el centro, en niveles, hasta la que un vecino cuenta en la tendencia de una zona
/// sin detalle.
const TOLERANCIA_BASE: f32 = 5.0;

/// Rango de escalas que se buscan en cada octava.
pub const ESCALA_MIN: f64 = 0.45;
pub const ESCALA_MAX: f64 = 1.12;

/// Media en una caja de radio `r`; en los bordes, solo con lo que hay.
pub(crate) fn caja(d: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut t = vec![0f32; w * h];
    for y in 0..h {
        let f = &d[y * w..][..w];
        let mut s: f64 = f[..r.min(w)].iter().map(|v| *v as f64).sum();
        for x in 0..w {
            if x + r < w {
                s += f[x + r] as f64;
            }
            if x > r {
                s -= f[x - r - 1] as f64;
            }
            let n = (x + r).min(w - 1) - x.saturating_sub(r) + 1;
            t[y * w + x] = (s / n as f64) as f32;
        }
    }
    let mut o = vec![0f32; w * h];
    let mut s = vec![0f64; w];
    for y in 0..r.min(h) {
        for x in 0..w {
            s[x] += t[y * w + x] as f64;
        }
    }
    for y in 0..h {
        if y + r < h {
            for x in 0..w {
                s[x] += t[(y + r) * w + x] as f64;
            }
        }
        if y > r {
            for x in 0..w {
                s[x] -= t[(y - r - 1) * w + x] as f64;
            }
        }
        let n = 1.0 / ((y + r).min(h - 1) - y.saturating_sub(r) + 1) as f64;
        for x in 0..w {
            o[y * w + x] = (s[x] * n) as f32;
        }
    }
    o
}

/// Media en caja sobre un cuadrado `n x n` que se repite.
fn caja_circular(d: &[f32], n: usize, r: usize) -> Vec<f32> {
    let m = 2 * r + 1;
    let mut t = vec![0f32; n * n];
    for y in 0..n {
        let f = &d[y * n..][..n];
        let mut s: f64 = (0..m).map(|i| f[(n + i - r) % n] as f64).sum();
        for x in 0..n {
            t[y * n + x] = (s / m as f64) as f32;
            s += f[(x + r + 1) % n] as f64 - f[(n + x - r) % n] as f64;
        }
    }
    let mut o = vec![0f32; n * n];
    let mut s = vec![0f64; n];
    for i in 0..m {
        let f = &t[(n + i - r) % n * n..][..n];
        s.iter_mut().zip(f).for_each(|(a, b)| *a += *b as f64);
    }
    for y in 0..n {
        let (mas, menos) = ((y + r + 1) % n * n, (n + y - r) % n * n);
        for x in 0..n {
            o[y * n + x] = (s[x] / m as f64) as f32;
            s[x] += t[mas + x] as f64 - t[menos + x] as f64;
        }
    }
    o
}

/// Ventana blanqueada y su espectro de potencia relativo al de su vecindad (media 1).
pub struct Blanqueada {
    pub plano: PlanoY,
    /// La ventana original, para estimar la máscara que usó el embebido.
    pub luma: PlanoY,
    pub potencia: Vec<f32>,
    pub n: usize,
}

/// Media local que no cruza bordes: solo entran los vecinos que se parecen al centro. Separable.
fn media_sin_bordes(y: &PlanoY, r: usize) -> Vec<f32> {
    let (w, h) = (y.ancho, y.alto);
    let d = &y.datos;
    // Tolerancia: pequeña si el detalle es escaso (planos con bordes), grande si todo es textura.
    let mut g = vec![0f32; w * h];
    for j in 0..h {
        for i in 0..w {
            let k = j * w + i;
            let gx = if i + 1 < w {
                (d[k + 1] - d[k]).abs()
            } else {
                0.0
            };
            let gy = if j + 1 < h {
                (d[k + w] - d[k]).abs()
            } else {
                0.0
            };
            g[k] = gx.max(gy).min(8.0);
        }
    }
    let mut t = caja(&g, w, h, 8);
    t.iter_mut()
        .for_each(|v| *v = TOLERANCIA_BASE + (*v * *v) * (*v * *v) / 15.0);
    let mut fila = vec![0f32; w * h];
    let (mut s, mut n) = (vec![0f32; w], vec![0f32; w]);
    for j in 0..h {
        let f = &d[j * w..][..w];
        let t = &t[j * w..][..w];
        s.fill(0.0);
        n.fill(0.0);
        for o in -(r as isize)..=r as isize {
            let (i0, i1) = (
                (-o).max(0) as usize,
                (w as isize - o.max(0)).max(0) as usize,
            );
            if i0 >= i1 {
                continue;
            }
            let v = &f[(i0 as isize + o) as usize..(i1 as isize + o) as usize];
            for (((s, n), (c, t)), v) in s[i0..i1]
                .iter_mut()
                .zip(&mut n[i0..i1])
                .zip(f[i0..i1].iter().zip(&t[i0..i1]))
                .zip(v)
            {
                let p = if (v - c).abs() < *t { 1.0 } else { 0.0 };
                *s += p * v;
                *n += p;
            }
        }
        for ((o, s), n) in fila[j * w..][..w].iter_mut().zip(&s).zip(&n) {
            *o = s / n;
        }
    }
    let mut out = vec![0f32; w * h];
    for j in 0..h {
        let c = &d[j * w..][..w];
        let t = &t[j * w..][..w];
        s.fill(0.0);
        n.fill(0.0);
        for jj in j.saturating_sub(r)..=(j + r).min(h - 1) {
            let v = &fila[jj * w..][..w];
            for (((s, n), (c, t)), v) in s.iter_mut().zip(&mut n).zip(c.iter().zip(t)).zip(v) {
                let p = if (v - c).abs() < *t { 1.0 } else { 1e-6 };
                *s += p * v;
                *n += p;
            }
        }
        for ((o, s), n) in out[j * w..][..w].iter_mut().zip(&s).zip(&n) {
            *o = s / n;
        }
    }
    out
}

/// Quita la tendencia local y divide por la desviación local, para que un borde fuerte no tape lo
/// que hay alrededor.
fn normalizar(y: &PlanoY) -> PlanoY {
    let (w, h) = (y.ancho, y.alto);
    let lento = media_sin_bordes(y, RADIO_TENDENCIA);
    let mut d: Vec<f32> = y.datos.iter().zip(&lento).map(|(a, b)| a - b).collect();
    let e: Vec<f32> = d.iter().map(|v| v * v).collect();
    let e = caja(&e, w, h, RADIO_ENERGIA);
    for (v, e) in d.iter_mut().zip(&e) {
        *v = (*v / (e + 0.3).sqrt()).clamp(-2.5, 2.5);
    }
    PlanoY {
        ancho: w,
        alto: h,
        datos: d,
    }
}

/// Blanquea una ventana. Trabaja con cualquier tamaño, pero está pensada para lados de hasta unos
/// 340 píxeles: la DFT cabe en 512 con holgura para interpolar.
pub fn blanquear(y: &PlanoY) -> Blanqueada {
    let (w, h) = (y.ancho, y.alto);
    let u = normalizar(y);
    let lado = w.max(h);
    let n = (lado + lado / 2).next_power_of_two();
    let mut z = vec![Complejo::default(); n * n];
    // Sin este borde suave, los picos de una textura se derraman por toda la DFT.
    let borde = |l: usize| -> Vec<f32> {
        (0..l)
            .map(|i| {
                let d = (i.min(l - 1 - i) as f64 + 0.5) / (BORDE_SUAVE * l as f64);
                (0.5 - 0.5 * (std::f64::consts::PI * d.min(1.0)).cos()) as f32
            })
            .collect()
    };
    let (vx, vy) = (borde(w), borde(h));
    for (j, fila) in u.datos.chunks_exact(w).enumerate() {
        for ((c, v), p) in z[j * n..].iter_mut().zip(fila).zip(&vx) {
            c.re = v * p * vy[j];
        }
    }
    let f = Fft2d::nueva(n, n);
    f.aplicar(&mut z, false);
    let mut p: Vec<f32> = z.iter().map(|c| c.re * c.re + c.im * c.im).collect();
    // Dos pasadas: la segunda no deja que un pico de la escena infle a sus vecinos.
    let r = (n / 90).max(1);
    let m = caja_circular(&p, n, r);
    let q: Vec<f32> = p.iter().zip(&m).map(|(p, m)| p.min(4.0 * m)).collect();
    let m = caja_circular(&q, n, r);
    let piso = 1e-6 * m.iter().sum::<f32>() / m.len() as f32 + 1e-12;
    for ((p, m), c) in p.iter_mut().zip(&m).zip(z.iter_mut()) {
        let rel = *p / (m + piso);
        let g = ((TOPE / rel.max(TOPE)) / (m + piso)).sqrt();
        c.re *= g;
        c.im *= g;
        *p = rel.min(TOPE_MAGNITUD);
    }
    f.aplicar(&mut z, true);
    let mut plano = PlanoY::nuevo(w, h);
    for (j, fila) in plano.datos.chunks_exact_mut(w).enumerate() {
        for (v, c) in fila.iter_mut().zip(&z[j * n..]) {
            *v = c.re * n as f32;
        }
    }
    Blanqueada {
        plano,
        luma: y.clone(),
        potencia: p,
        n,
    }
}

/// Geometría candidata: `afin` va del original (módulo la tesela) a la copia.
#[derive(Clone, Copy, Debug)]
pub struct Candidata {
    pub afin: Afin,
    /// Puntaje de la búsqueda en magnitud, en desviaciones.
    pub magnitud: f64,
    /// Correlación con la plantilla ya enderezada, en desviaciones.
    pub fase: f64,
}

/// Zonas por lado del pliegue.
const ZONAS: usize = 3;

struct Pliegue {
    /// Una tesela por zona, con su centro medio en coordenadas del original.
    zonas: Vec<(Vec<f32>, f64, f64, usize)>,
}

pub struct Estimador {
    pub parametros: Parametros,
    picos: Vec<Pico>,
    /// DFT conjugada del patrón de una tesela.
    patron: Vec<Complejo>,
    fft: Fft2d,
}

#[inline]
fn bilineal(p: &PlanoY, x: f64, y: f64) -> Option<f32> {
    if !(x >= 0.0 && y >= 0.0) {
        return None;
    }
    let (ix, iy) = (x as usize, y as usize);
    if ix + 1 >= p.ancho || iy + 1 >= p.alto {
        return None;
    }
    let (fx, fy) = ((x - ix as f64) as f32, (y - iy as f64) as f32);
    let a = &p.datos[iy * p.ancho + ix..][..2];
    let b = &p.datos[(iy + 1) * p.ancho + ix..][..2];
    let u = a[0] + (a[1] - a[0]) * fx;
    let v = b[0] + (b[1] - b[0]) * fx;
    Some(u + (v - u) * fy)
}

/// Rectángulo del original que cubre la copia: mínimos y máximos.
pub fn cobertura(a: &Afin, w: usize, h: usize) -> Option<[f64; 4]> {
    let i = a.inversa()?;
    let (x1, y1) = ((w - 1) as f64, (h - 1) as f64);
    let p = [(0.0, 0.0), (x1, 0.0), (0.0, y1), (x1, y1)].map(|(x, y)| i.aplicar(x, y));
    let f = |v: [f64; 4]| {
        (
            v.iter().copied().fold(f64::MAX, f64::min),
            v.iter().copied().fold(f64::MIN, f64::max),
        )
    };
    let (xa, xb) = f(p.map(|q| q.0));
    let (ya, yb) = f(p.map(|q| q.1));
    Some([xa, ya, xb, yb])
}

impl Estimador {
    pub fn nuevo(p: &Plantilla, parametros: Parametros) -> Self {
        let fft = Fft2d::nueva(TESELA, TESELA);
        let mut patron: Vec<Complejo> = p
            .patron()
            .iter()
            .map(|v| Complejo::nuevo(*v, 0.0))
            .collect();
        fft.aplicar(&mut patron, false);
        patron.iter_mut().for_each(|c| *c = c.conj());
        Self {
            picos: p.picos(parametros.picos),
            parametros,
            patron,
            fft,
        }
    }

    /// Búsqueda en log-polar: puntaje de cada (escala, rotación) para una deformación previa del
    /// original (volteo y escala vertical `aspecto`).
    pub fn magnitud(
        &self,
        lp: &LogPolar,
        aspecto: f64,
        volteo: bool,
        solo_angulos: Option<f64>,
        out: &mut Vec<Candidata>,
    ) {
        let q = &self.parametros;
        let a = lp.angulos;
        // Un pico (u, v) del original cae en (±u, v / aspecto) antes de escalar y rotar.
        let celdas: Vec<(isize, usize, f32)> = self
            .picos
            .iter()
            .map(|p| {
                let u = if volteo { -p.u } else { p.u };
                let (r, g) = lp.celda(u, p.v / aspecto);
                (r.round() as isize, g.round() as usize % a, p.peso)
            })
            .collect();
        let pasos = |s: f64| (s.ln() / lp.paso).round() as isize;
        let mut filas: Vec<(isize, Vec<f32>)> = Vec::new();
        for ds in pasos(ESCALA_MIN)..=pasos(ESCALA_MAX) {
            let mut acc = vec![0f32; a];
            let (mut n2, mut n1) = (0f32, 0f32);
            for &(r, g, w) in &celdas {
                let i = r - ds;
                if i < 0 || i as usize >= lp.radios {
                    continue;
                }
                let fila = &lp.datos[i as usize * 2 * a + g..][..a];
                acc.iter_mut().zip(fila).for_each(|(s, v)| *s += w * v);
                n2 += w * w;
                n1 += w;
            }
            // Bajo ruido, cada celda sigue una exponencial de media y desviación 1.
            let f = 1.0 / n2.max(1e-6).sqrt();
            acc.iter_mut().for_each(|s| *s = (*s - n1) * f);
            filas.push((ds, acc));
        }
        let dentro = |g: usize| {
            solo_angulos.map_or(true, |t| {
                let gr = 180.0 * g as f64 / a as f64;
                gr <= t || gr >= 180.0 - t
            })
        };
        // Máximos locales.
        let mut v: Vec<(f32, isize, usize)> = Vec::new();
        for i in 0..filas.len() {
            for g in (0..a).filter(|g| dentro(*g)) {
                let s = filas[i].1[g];
                if s < 2.0 {
                    continue;
                }
                let mut maximo = true;
                for f in filas[i.saturating_sub(1)..(i + 2).min(filas.len())].iter() {
                    for dg in [a - 1, 0, 1] {
                        maximo &= f.1[(g + dg) % a] <= s;
                    }
                }
                if maximo {
                    v.push((s, filas[i].0, g));
                }
            }
        }
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (s, ds, g) in v.into_iter().take(q.candidatas) {
            let e = (ds as f64 * lp.paso).exp();
            // Un giro de g celdas y uno de g menos media vuelta dan la misma magnitud; la fase
            // decide después entre los dos.
            let mut grados = 180.0 * g as f64 / a as f64;
            if grados > 90.0 {
                grados -= 180.0;
            }
            out.push(Candidata {
                afin: Afin::de_partes(e, e * aspecto, grados, volteo),
                magnitud: s as f64,
                fase: 0.0,
            });
        }
    }

    pub fn mapa(&self, b: &Blanqueada) -> LogPolar {
        let r0: f64 = 0.03 / ESCALA_MAX / 1.3 * 0.98;
        let paso = self.parametros.paso_ln;
        let radios = ((0.5 / r0).ln() / paso).ceil() as usize;
        LogPolar::remuestrear(&b.potencia, b.n, r0, paso, radios, self.parametros.angulos)
    }

    /// Endereza `g` y suma módulo la tesela, por zonas de la ventana `lado x lado` centrada en
    /// `centro` (coordenadas del original).
    fn plegar(&self, g: &PlanoY, a: &Afin, region: [f64; 4]) -> Pliegue {
        const T: usize = TESELA;
        let (x0, y0) = (region[0].ceil(), region[1].ceil());
        let (w, h) = (
            (region[2] - x0).max(1.0) as usize,
            (region[3] - y0).max(1.0) as usize,
        );
        let mut zonas = vec![(vec![0f32; T * T], 0f64, 0f64, 0usize); ZONAS * ZONAS];
        let bx = (x0 as i64).rem_euclid(T as i64) as usize;
        let by = (y0 as i64).rem_euclid(T as i64) as usize;
        // Tramo de i en que `c0 + i * m` queda dentro de [0, tope).
        let tramo = |c0: f64, m: f64, tope: f64, i0: usize, i1: usize| -> (usize, usize) {
            if m.abs() < 1e-9 {
                return if (0.0..tope).contains(&c0) {
                    (i0, i1)
                } else {
                    (0, 0)
                };
            }
            let (a, b) = (-c0 / m, (tope - c0) / m);
            let (a, b) = (a.min(b) + 1e-6, a.max(b) - 1e-6);
            let a = (a.ceil().max(0.0) as usize).max(i0);
            let b = ((b.floor() + 1.0).max(0.0) as usize).min(i1);
            (a, b.max(a))
        };
        let (tw, th) = ((g.ancho - 1) as f64, (g.alto - 1) as f64);
        for j in 0..h {
            let zy = j * ZONAS / h;
            let ty = (by + j) % T;
            let y = y0 + j as f64;
            let (cx0, cy0) = a.aplicar(x0, y);
            let (i0, i1) = tramo(cx0, a.m[0], tw, 0, w);
            let (i0, i1) = tramo(cy0, a.m[2], th, i0, i1);
            for zx in 0..ZONAS {
                let i0 = i0.max((zx * w).div_ceil(ZONAS));
                let i1 = i1.min(((zx + 1) * w).div_ceil(ZONAS));
                if i0 >= i1 {
                    continue;
                }
                let z = &mut zonas[zy * ZONAS + zx];
                let fila = &mut z.0[ty * T..][..T];
                for i in i0..i1 {
                    let cx = cx0 + i as f64 * a.m[0];
                    let cy = cy0 + i as f64 * a.m[2];
                    let (ix, iy) = (cx as usize, cy as usize);
                    let (fx, fy) = ((cx - ix as f64) as f32, (cy - iy as f64) as f32);
                    let k = iy * g.ancho + ix;
                    let (p, q) = (&g.datos[k..k + 2], &g.datos[k + g.ancho..k + g.ancho + 2]);
                    let u = p[0] + (p[1] - p[0]) * fx;
                    let v = q[0] + (q[1] - q[0]) * fx;
                    fila[(bx + i) % T] += u + (v - u) * fy;
                }
                let n = (i1 - i0) as f64;
                z.1 += n * (x0 + (i0 + i1 - 1) as f64 / 2.0);
                z.2 += n * y;
                z.3 += i1 - i0;
            }
        }
        for z in zonas.iter_mut().filter(|z| z.3 > 0) {
            z.1 /= z.3 as f64;
            z.2 /= z.3 as f64;
        }
        Pliegue { zonas }
    }

    /// Correlación circular de una tesela con el patrón, y con el patrón girado media vuelta en la
    /// parte imaginaria. El valor en `(dx, dy)` corresponde a que el patrón esté corrido esa cantidad.
    fn correlacion(&self, tesela: &[f32]) -> Vec<Complejo> {
        let mut z: Vec<Complejo> = tesela.iter().map(|v| Complejo::nuevo(*v, 0.0)).collect();
        self.fft.aplicar(&mut z, false);
        for (c, p) in z.iter_mut().zip(&self.patron) {
            // Girar una señal real media vuelta conjuga su DFT: F P* + i F* P*.
            let (a, b) = (c.por(*p), c.conj().por(*p));
            *c = Complejo::nuevo(a.re - b.im, a.im + b.re);
        }
        self.fft.aplicar(&mut z, true);
        z
    }

    /// Puntaje y corrimiento del patrón en la ventana entera, tal cual y con media vuelta.
    fn ubicar(&self, p: &Pliegue) -> [(f64, f64, f64); 2] {
        const T: usize = TESELA;
        let mut suma = vec![0f32; T * T];
        for z in &p.zonas {
            suma.iter_mut().zip(&z.0).for_each(|(s, v)| *s += v);
        }
        let c = self.correlacion(&suma);
        let sg = |v: usize| {
            if v > T / 2 {
                v as f64 - T as f64
            } else {
                v as f64
            }
        };
        [|c: &Complejo| c.re, |c: &Complejo| c.im].map(|f| {
            let rms = (c.iter().map(|v| f(v).powi(2) as f64).sum::<f64>() / c.len() as f64).sqrt();
            let (i, m) =
                c.iter()
                    .map(f)
                    .enumerate()
                    .fold((0, f32::MIN), |m, v| if v.1 > m.1 { v } else { m });
            (m as f64 / rms.max(1e-12), sg(i % T), sg(i / T))
        })
    }

    /// Verifica una candidata en las dos orientaciones que comparten magnitud.
    pub fn verificar(&self, g: &PlanoY, c: &Candidata, lado: usize) -> Candidata {
        let mut a = c.afin;
        // El origen en el centro de la ventana: media vuelta solo cambia el signo de la matriz.
        a.t = [(g.ancho - 1) as f64 / 2.0, (g.alto - 1) as f64 / 2.0];
        let mut mejor = Candidata { fase: 0.0, ..*c };
        let Some(region) = region_central(&a, g, lado) else {
            return mejor;
        };
        let [directa, girada] = self.ubicar(&self.plegar(g, &a, region));
        for ((z, dx, dy), signo) in [(directa, 1.0), (girada, -1.0)] {
            if z > mejor.fase {
                let mut b = a;
                b.m.iter_mut().for_each(|v| *v *= signo);
                let (tx, ty) = b.aplicar(dx, dy);
                b.t = [tx, ty];
                mejor = Candidata {
                    afin: b,
                    fase: z,
                    ..*c
                };
            }
        }
        mejor
    }

    /// Afina los seis parámetros con el corrimiento que mide cada zona.
    pub fn afinar(&self, g: &PlanoY, c: &Candidata, lado: usize, vueltas: usize) -> Candidata {
        const T: usize = TESELA;
        let mut mejor = *c;
        let mut a = c.afin;
        for vuelta in 0..=vueltas {
            let Some(region) = region_central(&a, g, lado) else {
                break;
            };
            let p = self.plegar(g, &a, region);
            let [(z, dx, dy), _] = self.ubicar(&p);
            // El patrón aparece corrido (dx, dy): el origen verdadero está ahí.
            let (tx, ty) = a.aplicar(dx, dy);
            a.t = [tx, ty];
            if vuelta > 0 && z < mejor.fase * 0.98 {
                break;
            }
            if z >= mejor.fase || vuelta == 0 {
                mejor = Candidata {
                    afin: a,
                    fase: z,
                    ..*c
                };
            }
            if vuelta == vueltas {
                break;
            }
            let mut obs: Vec<[f64; 5]> = Vec::new();
            for (t, x, y, n) in &p.zonas {
                if *n < T * T / 8 {
                    continue;
                }
                let c: Vec<f32> = self.correlacion(t).iter().map(|c| c.re).collect();
                let rms = (c.iter().map(|v| (v * v) as f64).sum::<f64>() / c.len() as f64).sqrt();
                // Cada zona se busca alrededor del corrimiento común.
                if let Some((ex, ey, m)) = pico_cercano(&c, (dx as isize, dy as isize), 6) {
                    let snr = m / rms.max(1e-12);
                    if snr > 2.5 {
                        obs.push([x - dx, y - dy, ex, ey, snr * snr]);
                    }
                }
            }
            let Some(d) = ajustar(&obs) else { break };
            // El patrón aparece en x + d(x): el punto verdadero x está en a(x + d(x)).
            a = a.tras(&d);
        }
        mejor
    }

    /// Geometrías más probables de una ventana, de mejor a peor.
    pub fn estimar(&self, b: &Blanqueada, primera: bool) -> Vec<Candidata> {
        let q = &self.parametros;
        let g = &b.plano;
        let lp = self.mapa(b);
        let mut v = Vec::new();
        self.magnitud(&lp, 1.0, false, None, &mut v);
        self.magnitud(&lp, 1.0, true, None, &mut v);
        for k in 1..=7 {
            for e in [k, -k] {
                self.magnitud(&lp, (0.03 * e as f64).exp(), false, Some(7.0), &mut v);
            }
        }
        for volteo in [false, true] {
            if primera {
                v.push(Candidata {
                    afin: Afin::de_partes(1.0, 1.0, 0.0, volteo),
                    magnitud: 99.0,
                    fase: 0.0,
                });
            }
        }
        v.sort_by(|a, b| b.magnitud.total_cmp(&a.magnitud));
        v.truncate(q.candidatas + 2);
        let mut vistas: Vec<Candidata> = Vec::new();
        for c in &v {
            let c = self.verificar(g, c, 256);
            vistas.push(c);
            if c.fase >= FASE_SEGURA {
                break;
            }
        }
        let mut v = vistas;
        v.sort_by(|a, b| b.fase.total_cmp(&a.fase));
        v.truncate(FINALISTAS);
        let mut v: Vec<Candidata> = v.iter().map(|c| self.afinar(g, c, 256, 4)).collect();
        v.sort_by(|a, b| b.fase.total_cmp(&a.fase));
        v
    }
}

/// Mitad de tamaño, promediando de a cuatro píxeles.
pub fn reducir(p: &PlanoY) -> PlanoY {
    let (w, h) = (p.ancho / 2, p.alto / 2);
    let mut o = PlanoY::nuevo(w, h);
    for y in 0..h {
        let (a, b) = (
            &p.datos[2 * y * p.ancho..],
            &p.datos[(2 * y + 1) * p.ancho..],
        );
        for x in 0..w {
            o.datos[y * w + x] = 0.25 * (a[2 * x] + a[2 * x + 1] + b[2 * x] + b[2 * x + 1]);
        }
    }
    o
}

/// Coeficientes de la ventana sumados por ranura del mosaico, con la rejilla corrida un número
/// desconocido de teselas.
pub struct Suma {
    /// `bloque del mosaico * FRECUENCIAS + f`.
    pub ranuras: Vec<f32>,
}

/// Frecuencias que la máscara llega a activar (con `RMS_MAX`, como mucho seis por bloque).
pub const FRECUENCIAS: usize = 6;

/// Acumula los coeficientes DCT de la ventana enderezada. Cada bloque pesa según la amplitud que la
/// máscara le habría dado; la escena ya quedó normalizada al blanquear.
pub fn acumular(b: &Blanqueada, a: &Afin) -> Option<Suma> {
    let c = cobertura(a, b.plano.ancho, b.plano.alto)?;
    let mut ranuras = vec![0f32; M * M * FRECUENCIAS];
    let bases: Vec<dct::Bloque> = dct::FRECUENCIAS_MEDIAS[..FRECUENCIAS]
        .iter()
        .map(|k| dct::base(*k))
        .collect();
    let (bx0, by0) = ((c[0] / 8.0).floor() as i64, (c[1] / 8.0).floor() as i64);
    let (bx1, by1) = ((c[2] / 8.0).ceil() as i64, (c[3] / 8.0).ceil() as i64);
    for by in by0..by1 {
        for bx in bx0..bx1 {
            let (mut px, mut py) = ([0f32; 64], [0f32; 64]);
            let mut dentro = 0;
            for k in 0..64 {
                let (x, y) = (bx * 8 + k as i64 % 8, by * 8 + k as i64 / 8);
                let (cx, cy) = a.aplicar(x as f64, y as f64);
                if let (Some(v), Some(l)) = (bicubica(&b.plano, cx, cy), bilineal(&b.luma, cx, cy))
                {
                    px[k] = v;
                    py[k] = l;
                    dentro += 1;
                }
            }
            if dentro < 32 {
                continue;
            }
            let n = dentro as f32;
            let m = py.iter().sum::<f32>() / n;
            let v = py.iter().map(|v| v * v).sum::<f32>() / n - m * m;
            let r = mascara::reparto(v.max(0.0), m);
            let tb = by.rem_euclid(M as i64) as usize * M + bx.rem_euclid(M as i64) as usize;
            for j in 0..r.activos.min(FRECUENCIAS) {
                let f = mascara::frecuencia_v2(indice_tesela(tb), j);
                ranuras[tb * FRECUENCIAS + f] += r.amplitud * punto(&px, &bases[f]);
            }
        }
    }
    Some(Suma { ranuras })
}

impl Suma {
    /// Correlación suave por posición de la carga si el origen está corrido `(px, py)` teselas.
    pub fn suaves(&self, ens: &Ensanchado, px: usize, py: usize) -> Vec<f32> {
        let nf = dct::FRECUENCIAS_MEDIAS.len();
        let mut r = vec![0f32; ens.n_bits + 1];
        for tb in 0..M * M {
            let x = (tb % M + px * TESELA_BLOQUES) % M;
            let y = (tb / M + py * TESELA_BLOQUES) % M;
            let s = (y * M + x) * nf;
            for (f, v) in self.ranuras[tb * FRECUENCIAS..][..FRECUENCIAS]
                .iter()
                .enumerate()
            {
                // La última casilla recoge las ranuras de la plantilla.
                r[ens.chip[s + f] as usize] += ens.signo[s + f] * v;
            }
        }
        r.truncate(ens.n_bits);
        r
    }
}

/// Región del original, de hasta `lado` por eje, alrededor del centro de la ventana.
fn region_central(a: &Afin, g: &PlanoY, lado: usize) -> Option<[f64; 4]> {
    let c = cobertura(a, g.ancho, g.alto)?;
    let eje = |lo: f64, hi: f64| {
        let (m, r) = ((lo + hi) / 2.0, ((hi - lo) / 2.0).min(lado as f64 / 2.0));
        (m - r, m + r)
    };
    let ((xa, xb), (ya, yb)) = (eje(c[0], c[2]), eje(c[1], c[3]));
    (xb - xa >= 16.0 && yb - ya >= 16.0).then_some([xa, ya, xb, yb])
}

/// Máximo a menos de `r` de `centro` en una correlación circular, con ajuste parabólico. Devuelve la
/// distancia al centro y el valor.
fn pico_cercano(c: &[f32], centro: (isize, isize), r: isize) -> Option<(f64, f64, f64)> {
    const T: isize = TESELA as isize;
    let v = |x: isize, y: isize| {
        let (x, y) = ((x + centro.0).rem_euclid(T), (y + centro.1).rem_euclid(T));
        c[(y * T + x) as usize] as f64
    };
    let mut m = (f64::MIN, 0, 0);
    for y in -r..=r {
        for x in -r..=r {
            if v(x, y) > m.0 {
                m = (v(x, y), x, y);
            }
        }
    }
    let (p, x, y) = m;
    if p <= 0.0 || x.abs() == r || y.abs() == r {
        return None;
    }
    let sub = |a: f64, b: f64| {
        let d = a + b - 2.0 * p;
        if d < 0.0 {
            (0.5 * (a - b) / d).clamp(-0.5, 0.5)
        } else {
            0.0
        }
    };
    Some((
        x as f64 + sub(v(x - 1, y), v(x + 1, y)),
        y as f64 + sub(v(x, y - 1), v(x, y + 1)),
        p,
    ))
}

/// Mínimos cuadrados con peso de `d(x) = t + D x` sobre observaciones `[x, y, dx, dy, peso]`. Con
/// menos de cuatro zonas solo ajusta la traslación. Devuelve `x + d(x)`.
fn ajustar(obs: &[[f64; 5]]) -> Option<Afin> {
    let sw: f64 = obs.iter().map(|o| o[4]).sum();
    if sw <= 0.0 {
        return None;
    }
    let media = |k: usize| obs.iter().map(|o| o[k] * o[4]).sum::<f64>() / sw;
    let (mx, my, mdx, mdy) = (media(0), media(1), media(2), media(3));
    let mut d = [0f64; 4];
    if obs.len() >= 4 {
        let s = |f: &dyn Fn(&[f64; 5]) -> f64| obs.iter().map(|o| o[4] * f(o)).sum::<f64>();
        let xx = s(&|o| (o[0] - mx) * (o[0] - mx));
        let yy = s(&|o| (o[1] - my) * (o[1] - my));
        let xy = s(&|o| (o[0] - mx) * (o[1] - my));
        let det = xx * yy - xy * xy;
        if det > 1e-6 * xx * yy {
            for k in 0..2 {
                let a = s(&|o| (o[0] - mx) * o[2 + k]);
                let b = s(&|o| (o[1] - my) * o[2 + k]);
                d[2 * k] = (a * yy - b * xy) / det;
                d[2 * k + 1] = (b * xx - a * xy) / det;
            }
        }
    }
    Some(Afin {
        m: [1.0 + d[0], d[1], d[2], 1.0 + d[3]],
        t: [mdx - d[0] * mx - d[1] * my, mdy - d[2] * mx - d[3] * my],
    })
}
