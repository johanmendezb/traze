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
    afin::{bicubica, cubicos, Afin},
    carga::VersionAlgoritmo,
    dct,
    espectro::{indice_tesela, punto, Ensanchado, MOSAICO_BLOQUES as M},
    fft::{Complejo, Fft2d},
    logpolar::LogPolar,
    mascara::Perfil,
    plantilla::{Pico, Plantilla, TESELA, TESELA_BLOQUES},
    proyectiva::{Proyectiva, Sistema},
    PlanoY,
};

/// Parámetros de la búsqueda, elegidos en la bitácora de E8 con semillas de calibración.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Parametros {
    pub picos: usize,
    pub angulos: usize,
    pub paso_ln: f64,
    pub candidatas: usize,
    pub ventana: usize,
    /// Escalas sin giro una por una y región creciente. Solo se midieron con la plantilla de la versión 4 y
    /// buscar todo cuesta el doble, así que las anteriores se leen como siempre.
    pub extendida: bool,
}

impl Default for Parametros {
    fn default() -> Self {
        Self {
            picos: 250,
            angulos: 360,
            paso_ln: 0.01,
            candidatas: 40,
            ventana: 340,
            extendida: true,
        }
    }
}

impl Parametros {
    pub(crate) fn para(v: VersionAlgoritmo) -> Self {
        Self {
            extendida: v >= VersionAlgoritmo::V4,
            ..Self::default()
        }
    }
}

/// Transformaciones que se afinan y se prueban por ventana.
pub(crate) const FINALISTAS: usize = 4;
/// Correlación de fase con la que se deja de verificar candidatas: en la bitácora de E8 ninguna
/// geometría equivocada pasó de 9,6.
const FASE_SEGURA: f64 = 12.0;
/// Lado mínimo de una ventana.
pub(crate) const LADO_MINIMO: usize = 32;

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
pub(crate) const ESCALA_MIN: f64 = 0.45;
pub(crate) const ESCALA_MAX: f64 = 1.12;

/// Media en una caja de radio `r`; en los bordes, solo con lo que hay.
pub fn media_en_caja(d: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    if w == 0 || h == 0 || w.checked_mul(h).is_none_or(|n| n > d.len()) {
        return Vec::new();
    }
    // Un radio mayor que la imagen ya lo abarca todo.
    let r = r.min(w.max(h));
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
    pub(crate) luma: PlanoY,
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
    let mut t = media_en_caja(&g, w, h, 8);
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
    let e = media_en_caja(&e, w, h, RADIO_ENERGIA);
    for (v, e) in d.iter_mut().zip(&e) {
        *v = (*v / (e + 0.3).sqrt()).clamp(-2.5, 2.5);
    }
    PlanoY {
        ancho: w,
        alto: h,
        datos: d,
    }
}

/// Lado más largo que se blanquea: la DFT es cuadrada y por encima no cabe en memoria.
const LADO_BLANQUEABLE: usize = 4096;

impl Blanqueada {
    /// Los campos públicos se pueden cambiar después de blanquear; así se sabe si siguen cuadrando.
    fn coherente(&self) -> bool {
        self.plano.completo()
            && self.luma.completo()
            && (self.plano.ancho, self.plano.alto) == (self.luma.ancho, self.luma.alto)
    }
}

/// Blanquea una ventana. Una ventana vacía, con datos cortos o de más de 4096 píxeles de lado da un
/// resultado vacío, del que no sale ninguna candidata. Trabaja con cualquier tamaño, pero está pensada para lados de hasta unos
/// 340 píxeles: la DFT cabe en 512 con holgura para interpolar.
pub fn blanquear(y: &PlanoY) -> Blanqueada {
    let (w, h) = (y.ancho, y.alto);
    if !y.completo() || w.max(h) > LADO_BLANQUEABLE {
        return Blanqueada {
            plano: PlanoY::nuevo(0, 0),
            luma: PlanoY::nuevo(0, 0),
            potencia: Vec::new(),
            n: 0,
        };
    }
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

/// Geometría candidata: `geo` va del original (módulo la tesela) a la copia.
#[derive(Clone, Copy, Debug)]
pub struct Candidata {
    pub geo: Proyectiva,
    /// Puntaje de la búsqueda en magnitud, en desviaciones.
    pub(crate) magnitud: f64,
    /// Correlación con la plantilla ya enderezada, en desviaciones.
    pub fase: f64,
}

/// Zonas por lado del pliegue de una ventana y del de una región grande.
const ZONAS: usize = 3;
const ZONAS_REGION: usize = 4;
/// Paso, en logaritmo, de la búsqueda de escalas sin giro: en los bordes de la región de 256 píxeles el
/// error queda en medio píxel.
const PASO_EJES: f64 = 0.008;

struct Pliegue {
    /// Una tesela por zona, con su centro medio en coordenadas del original.
    zonas: Vec<(Vec<f32>, f64, f64, usize)>,
}

pub struct Estimador {
    pub(crate) parametros: Parametros,
    picos: Vec<Pico>,
    /// DFT conjugada del patrón de una tesela.
    patron: Vec<Complejo>,
    fft: Fft2d,
}

#[inline]
fn bilineal(p: &PlanoY, x: f64, y: f64) -> Option<f32> {
    // Con decimales: un punto tras el horizonte llega como infinito y `x as usize + 1` daría la vuelta a cero.
    if !(x >= 0.0 && y >= 0.0 && x < p.ancho as f64 - 1.0 && y < p.alto as f64 - 1.0) {
        return None;
    }
    let (ix, iy) = (x as usize, y as usize);
    let (fx, fy) = ((x - ix as f64) as f32, (y - iy as f64) as f32);
    let a = &p.datos[iy * p.ancho + ix..][..2];
    let b = &p.datos[(iy + 1) * p.ancho + ix..][..2];
    let u = a[0] + (a[1] - a[0]) * fx;
    let v = b[0] + (b[1] - b[0]) * fx;
    Some(u + (v - u) * fy)
}

/// Rectángulo del original que cubre la copia: mínimos y máximos.
pub(crate) fn cobertura(a: &Proyectiva, w: usize, h: usize) -> Option<[f64; 4]> {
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
    [xa, ya, xb, yb]
        .iter()
        .all(|v| v.is_finite())
        .then_some([xa, ya, xb, yb])
}

/// Ángulos que admite la búsqueda, muy por encima de los que se usan.
const ANGULOS_MAXIMOS: usize = 3_600;
/// Paso mínimo en logaritmo de la escala: con menos, la log-polar no cabe en memoria.
const PASO_MINIMO: f64 = 1e-3;

impl Estimador {
    /// El número de ángulos se lleva al rango de 1 a 3.600 y el paso a 0,001 o más.
    pub fn nuevo(p: &Plantilla, mut parametros: Parametros) -> Self {
        parametros.angulos = parametros.angulos.clamp(1, ANGULOS_MAXIMOS);
        parametros.paso_ln = parametros.paso_ln.max(PASO_MINIMO);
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
    pub(crate) fn magnitud(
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
            solo_angulos.is_none_or(|t| {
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
                geo: Afin::de_partes(e, e * aspecto, grados, volteo).into(),
                magnitud: s as f64,
                fase: 0.0,
            });
        }
    }

    pub(crate) fn mapa(&self, b: &Blanqueada) -> LogPolar {
        let r0: f64 = 0.03 / ESCALA_MAX / 1.3 * 0.98;
        let paso = self.parametros.paso_ln;
        let radios = ((0.5 / r0).ln() / paso).ceil() as usize;
        LogPolar::remuestrear(&b.potencia, b.n, r0, paso, radios, self.parametros.angulos)
    }

    /// Endereza `g` y suma módulo la tesela, por `n x n` zonas de `region` (coordenadas del original).
    fn plegar(&self, g: &PlanoY, geo: &Proyectiva, region: [f64; 4], n: usize) -> Pliegue {
        const T: usize = TESELA;
        if geo.es_afin() {
            return self.plegar_afin(g, &geo.afin_en(0.0, 0.0), region, n);
        }
        let (x0, y0) = (region[0].ceil(), region[1].ceil());
        let (w, h) = (
            (region[2] - x0).max(1.0) as usize,
            (region[3] - y0).max(1.0) as usize,
        );
        let mut zonas = vec![(vec![0f32; T * T], 0f64, 0f64, 0usize); n * n];
        let bx = (x0 as i64).rem_euclid(T as i64) as usize;
        let by = (y0 as i64).rem_euclid(T as i64) as usize;
        for j in 0..h {
            let y = y0 + j as f64;
            for zx in 0..n {
                let z = &mut zonas[j * n / h * n + zx];
                let fila = &mut z.0[(by + j) % T * T..][..T];
                for i in (zx * w).div_ceil(n)..((zx + 1) * w).div_ceil(n) {
                    let x = x0 + i as f64;
                    let (cx, cy) = geo.aplicar(x, y);
                    if let Some(v) = bilineal(g, cx, cy) {
                        fila[(bx + i) % T] += v;
                        z.1 += x;
                        z.2 += y;
                        z.3 += 1;
                    }
                }
            }
        }
        for z in zonas.iter_mut().filter(|z| z.3 > 0) {
            z.1 /= z.3 as f64;
            z.2 /= z.3 as f64;
        }
        Pliegue { zonas }
    }

    fn plegar_afin(&self, g: &PlanoY, a: &Afin, region: [f64; 4], zonas_lado: usize) -> Pliegue {
        const T: usize = TESELA;
        let (x0, y0) = (region[0].ceil(), region[1].ceil());
        let (w, h) = (
            (region[2] - x0).max(1.0) as usize,
            (region[3] - y0).max(1.0) as usize,
        );
        let mut zonas = vec![(vec![0f32; T * T], 0f64, 0f64, 0usize); zonas_lado * zonas_lado];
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
            let zy = j * zonas_lado / h;
            let ty = (by + j) % T;
            let y = y0 + j as f64;
            let (cx0, cy0) = a.aplicar(x0, y);
            let (i0, i1) = tramo(cx0, a.m[0], tw, 0, w);
            let (i0, i1) = tramo(cy0, a.m[2], th, i0, i1);
            for zx in 0..zonas_lado {
                let i0 = i0.max((zx * w).div_ceil(zonas_lado));
                let i1 = i1.min(((zx + 1) * w).div_ceil(zonas_lado));
                if i0 >= i1 {
                    continue;
                }
                let z = &mut zonas[zy * zonas_lado + zx];
                let fila = &mut z.0[ty * T..][..T];
                for i in i0..i1 {
                    let cx = cx0 + i as f64 * a.m[0];
                    let cy = cy0 + i as f64 * a.m[2];
                    let (mut ix, mut iy) = (cx as usize, cy as usize);
                    // Con un giro de 90 grados el redondeo puede dejar el punto un ulp fuera del
                    // tramo. Solo en ese caso se lee desde la última pareja de píxeles.
                    if (iy + 1) * g.ancho + ix + 2 > g.datos.len() {
                        ix = ix.min(g.ancho - 2);
                        iy = iy.min(g.alto - 2);
                    }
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

    /// Verifica una candidata sin perspectiva en las dos orientaciones que comparten magnitud.
    pub(crate) fn verificar(&self, g: &PlanoY, c: &Candidata, lado: usize) -> Candidata {
        let mut a = c.geo.afin_en(0.0, 0.0);
        // El origen en el centro de la ventana: media vuelta solo cambia el signo de la matriz.
        a.t = [(g.ancho - 1) as f64 / 2.0, (g.alto - 1) as f64 / 2.0];
        let mut mejor = Candidata { fase: 0.0, ..*c };
        let Some(region) = region_central(&a.into(), g, lado) else {
            return mejor;
        };
        let [directa, girada] = self.ubicar(&self.plegar_afin(g, &a, region, 1));
        for ((z, dx, dy), signo) in [(directa, 1.0), (girada, -1.0)] {
            if z > mejor.fase {
                let mut b = a;
                b.m.iter_mut().for_each(|v| *v *= signo);
                let (tx, ty) = b.aplicar(dx, dy);
                b.t = [tx, ty];
                mejor = Candidata {
                    geo: b.into(),
                    fase: z,
                    ..*c
                };
            }
        }
        mejor
    }

    /// Afina con el corrimiento que mide cada zona de una región fija: primero los seis parámetros
    /// afines y, con `perspectiva`, también los dos que faltan.
    fn ajustar_region(
        &self,
        g: &PlanoY,
        c: &Candidata,
        region: impl Fn(&Proyectiva) -> Option<[f64; 4]>,
        (zonas, vueltas, perspectiva): (usize, usize, bool),
    ) -> Candidata {
        const T: usize = TESELA;
        let mut mejor = *c;
        let mut a = c.geo;
        for vuelta in 0..=vueltas {
            let Some(region) = region(&a) else {
                break;
            };
            let p = self.plegar(g, &a, region, zonas);
            let [(z, dx, dy), _] = self.ubicar(&p);
            // El patrón aparece corrido (dx, dy): el origen verdadero está ahí.
            a = a.tras(
                &Afin {
                    t: [dx, dy],
                    ..Afin::IDENTIDAD
                }
                .into(),
            );
            if vuelta > 0 && z < mejor.fase * 0.98 {
                break;
            }
            if z >= mejor.fase || vuelta == 0 {
                mejor = Candidata {
                    geo: a,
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
            let d = if perspectiva {
                ajustar_todo(&obs)
            } else {
                None
            };
            let Some(d) = d.or_else(|| ajustar(&obs).map(Proyectiva::from)) else {
                break;
            };
            // El patrón aparece en x + d(x): el punto verdadero x está en a(x + d(x)).
            a = a.tras(&d);
        }
        mejor
    }

    /// Afina una geometría dentro de su ventana. La perspectiva solo se acepta si mejora claramente la
    /// correlación: en una copia plana agrega ruido.
    pub(crate) fn afinar(
        &self,
        g: &PlanoY,
        c: &Candidata,
        lado: usize,
        vueltas: usize,
    ) -> Candidata {
        let region = |a: &Proyectiva| region_central(a, g, lado);
        let plana = self.ajustar_region(g, c, region, (ZONAS, vueltas, false));
        let curva = self.ajustar_region(g, &plana, region, (ZONAS, vueltas, true));
        if curva.fase > 1.04 * plana.fase {
            curva
        } else {
            plana
        }
    }

    /// Extiende por toda la copia una geometría hallada en una ventana. La región crece de a poco y en
    /// cada paso se vuelve a ajustar: un error que no se nota en 256 píxeles deja la huella en contrafase
    /// a 1.000. Devuelve también la región cubierta.
    pub(crate) fn crecer(&self, l: &mut Lienzo, c: &Candidata) -> Option<(Candidata, [f64; 4])> {
        let _medida = crate::tiempos::alineando();
        let (w, h) = (l.luma.ancho, l.luma.alto);
        let i = c.geo.inversa()?;
        let (mx, my) = l.centro;
        let (ox, oy) = i.aplicar(mx, my);
        let mut mejor = *c;
        let mut cubierta = None;
        for lado in LADOS_REGION {
            let region = |a: &Proyectiva| -> Option<[f64; 4]> {
                let c = cobertura(a, w, h)?;
                let r = lado as f64 / 2.0;
                let v = [
                    c[0].max(ox - r),
                    c[1].max(oy - r),
                    c[2].min(ox + r),
                    c[3].min(oy + r),
                ];
                (v[2] - v[0] >= 32.0 && v[3] - v[1] >= 32.0).then_some(v)
            };
            let Some(r) = region(&mejor.geo) else { break };
            l.preparar(&mejor.geo, r);
            let partida = Candidata { fase: 0.0, ..mejor };
            let n = self.ajustar_region(&l.plano, &partida, region, (ZONAS_REGION, 3, true));
            if n.fase < 0.8 * mejor.fase {
                break;
            }
            mejor = n;
            cubierta = region(&mejor.geo);
            let todo = cobertura(&mejor.geo, w, h)?;
            if r == todo {
                break;
            }
        }
        let r = cubierta?;
        l.preparar(&mejor.geo, r);
        Some((mejor, r))
    }

    /// Escalas sin giro, una por una y con fase: la suma coherente ve la plantilla donde la magnitud ya
    /// no la distingue, y reducir sin girar es lo que hace una app.
    fn ejes(&self, g: &PlanoY) -> Vec<Candidata> {
        let n = ((ESCALA_MAX / ESCALA_MIN).ln() / PASO_EJES).ceil() as usize;
        (0..=n)
            .map(|k| {
                let e = ESCALA_MIN * (k as f64 * PASO_EJES).exp();
                let c = Candidata {
                    geo: Afin::de_partes(e, e, 0.0, false).into(),
                    magnitud: 0.0,
                    fase: 0.0,
                };
                self.verificar(g, &c, 256)
            })
            .collect()
    }

    /// Geometrías más probables de una ventana, de mejor a peor.
    pub fn estimar(&self, b: &Blanqueada, primera: bool) -> Vec<Candidata> {
        let _medida = crate::tiempos::alineando();
        // La DFT tiene que ser la de esta ventana: cuadrada, de lado potencia de 2 y completa.
        let dft = b.n.is_power_of_two() && b.n.checked_mul(b.n) == Some(b.potencia.len());
        if !(b.coherente() && dft) {
            return Vec::new();
        }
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
                    geo: Afin::de_partes(1.0, 1.0, 0.0, volteo).into(),
                    magnitud: 99.0,
                    fase: 0.0,
                });
            }
        }
        v.sort_by(|a, b| b.magnitud.total_cmp(&a.magnitud));
        v.truncate(q.candidatas.saturating_add(2));
        let mut vistas: Vec<Candidata> = Vec::new();
        for c in &v {
            let c = self.verificar(g, c, 256);
            vistas.push(c);
            if c.fase >= FASE_SEGURA {
                break;
            }
        }
        let mut v = vistas;
        if q.extendida && v.iter().all(|c| c.fase < FASE_SEGURA) {
            v.extend(self.ejes(g));
        }
        v.sort_by(|a, b| b.fase.total_cmp(&a.fase));
        v.truncate(FINALISTAS);
        let mut v: Vec<Candidata> = v.iter().map(|c| self.afinar(g, c, 256, 4)).collect();
        v.sort_by(|a, b| b.fase.total_cmp(&a.fase));
        v
    }
}

/// Mitad de tamaño, promediando de a cuatro píxeles.
pub fn reducir(p: &PlanoY) -> PlanoY {
    if !p.completo() {
        return PlanoY::nuevo(0, 0);
    }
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
    pub(crate) ranuras: Vec<f32>,
}

/// Frecuencias que la máscara llega a activar (con `RMS_MAX`, como mucho seis por bloque).
pub(crate) const FRECUENCIAS: usize = 6;

/// Acumula los coeficientes DCT de la ventana enderezada.
pub fn acumular(b: &Blanqueada, a: &Proyectiva, p: &Perfil) -> Option<Suma> {
    acumular_pila(std::slice::from_ref(b), a, p)
}

/// Lo mismo sumando varias ventanas iguales, una por cuadro. Las posiciones se calculan una sola vez.
pub fn acumular_pila(v: &[Blanqueada], a: &Proyectiva, p: &Perfil) -> Option<Suma> {
    let g = &v.first()?.plano;
    let igual = |b: &Blanqueada| (b.plano.ancho, b.plano.alto) == (g.ancho, g.alto);
    if !v.iter().all(|b| b.coherente() && igual(b)) {
        return None;
    }
    let c = cobertura(a, g.ancho, g.alto)?;
    let planos: Vec<_> = v.iter().map(|b| (&b.plano, &b.luma)).collect();
    sumar_region(&planos, a, c, p)
}

/// Acumula los coeficientes DCT de una región del original. Cada bloque pesa según la amplitud que la
/// máscara le habría dado; la escena ya quedó normalizada al blanquear.
pub(crate) fn acumular_region(
    plano: &PlanoY,
    luma: &PlanoY,
    a: &Proyectiva,
    c: [f64; 4],
    perfil: &Perfil,
) -> Option<Suma> {
    sumar_region(&[(plano, luma)], a, c, perfil)
}

/// De dónde se lee un píxel enderezado: el píxel de la copia arriba a la izquierda y los pesos.
#[derive(Clone, Copy, Default)]
struct Muestra {
    k: usize,
    x: f64,
    y: f64,
    wx: [f32; 4],
    wy: [f32; 4],
    f: (f32, f32),
    /// Lejos del borde: los dieciséis vecinos existen.
    interior: bool,
}

fn sumar_region(
    planos: &[(&PlanoY, &PlanoY)],
    a: &Proyectiva,
    c: [f64; 4],
    perfil: &Perfil,
) -> Option<Suma> {
    // Una geometría absurda pediría recorrer un original enorme.
    if (c[2] - c[0]) * (c[3] - c[1]) > 4e7 {
        return None;
    }
    let mut ranuras = vec![0f32; M * M * FRECUENCIAS];
    let bases: Vec<dct::Bloque> = dct::FRECUENCIAS_MEDIAS[..FRECUENCIAS]
        .iter()
        .map(|k| dct::base(*k))
        .collect();
    let (w, h) = (planos[0].0.ancho, planos[0].0.alto);
    let (bx0, by0) = ((c[0] / 8.0).floor() as i64, (c[1] / 8.0).floor() as i64);
    let (bx1, by1) = ((c[2] / 8.0).ceil() as i64, (c[3] / 8.0).ceil() as i64);
    let mut muestras = [Muestra::default(); 64];
    for by in by0..by1 {
        for bx in bx0..bx1 {
            // Píxeles del bloque que caen en la copia.
            let mut lugares = [0usize; 64];
            let mut dentro = 0;
            for k in 0..64 {
                let (x, y) = (bx * 8 + k as i64 % 8, by * 8 + k as i64 / 8);
                let (x, y) = a.aplicar(x as f64, y as f64);
                if !(x >= 0.0 && y >= 0.0 && x < w as f64 - 1.0 && y < h as f64 - 1.0) {
                    continue;
                }
                let (ix, iy) = (x as usize, y as usize);
                let f = ((x - ix as f64) as f32, (y - iy as f64) as f32);
                muestras[dentro] = Muestra {
                    k: iy * w + ix,
                    x,
                    y,
                    wx: cubicos(f.0),
                    wy: cubicos(f.1),
                    f,
                    interior: ix >= 1 && iy >= 1 && ix + 2 < w && iy + 2 < h,
                };
                lugares[dentro] = k;
                dentro += 1;
            }
            if dentro < 32 {
                continue;
            }
            let tb = by.rem_euclid(M as i64) as usize * M + bx.rem_euclid(M as i64) as usize;
            let n = dentro as f32;
            for (plano, luma) in planos {
                let mut px = [0f32; 64];
                let (mut s, mut s2) = (0f32, 0f32);
                for (m, lugar) in muestras[..dentro].iter().zip(&lugares) {
                    let l = [&luma.datos[m.k..][..2], &luma.datos[m.k + w..][..2]];
                    let [u, v] = l.map(|p| p[0] + (p[1] - p[0]) * m.f.0);
                    let l = u + (v - u) * m.f.1;
                    s += l;
                    s2 += l * l;
                    px[*lugar] = if m.interior {
                        let mut s = 0.0;
                        for (j, wy) in m.wy.iter().enumerate() {
                            let f = &plano.datos[m.k + j * w - w - 1..][..4];
                            let wx = &m.wx;
                            s += wy * (f[0] * wx[0] + f[1] * wx[1] + f[2] * wx[2] + f[3] * wx[3]);
                        }
                        s
                    } else {
                        bicubica(plano, m.x, m.y).unwrap_or(0.0)
                    };
                }
                let m = s / n;
                let r = perfil.reparto((s2 / n - m * m).max(0.0), m);
                for j in 0..r.activos.min(FRECUENCIAS) {
                    let f = perfil.frecuencia(indice_tesela(tb), r.activos, j);
                    ranuras[tb * FRECUENCIAS + f] += r.amplitud * punto(&px, &bases[f]);
                }
            }
        }
    }
    Some(Suma { ranuras })
}

/// Lados de la región, en píxeles del original, en cada paso de [`Estimador::crecer`].
const LADOS_REGION: [usize; 5] = [320, 480, 720, 1080, 1600];
/// Lado de cada pieza del lienzo y margen con el que se blanquea para que su borde suave caiga fuera.
const PIEZA: usize = 240;
const MARGEN: usize = 50;

/// Una copia que se blanquea por piezas, a medida que la región crece.
pub(crate) struct Lienzo<'a> {
    pub(crate) luma: &'a PlanoY,
    pub plano: PlanoY,
    /// Centro de la ventana donde se halló la geometría.
    pub(crate) centro: (f64, f64),
    hechas: Vec<bool>,
}

impl<'a> Lienzo<'a> {
    pub(crate) fn nuevo(luma: &'a PlanoY) -> Self {
        let n = luma.ancho.div_ceil(PIEZA) * luma.alto.div_ceil(PIEZA);
        Self {
            luma,
            plano: PlanoY::nuevo(luma.ancho, luma.alto),
            centro: (0.0, 0.0),
            hechas: vec![false; n],
        }
    }

    /// Blanquea las piezas que toca la región.
    fn preparar(&mut self, a: &Proyectiva, r: [f64; 4]) {
        let (w, h) = (self.luma.ancho, self.luma.alto);
        let nx = w.div_ceil(PIEZA);
        let p =
            [(r[0], r[1]), (r[2], r[1]), (r[0], r[3]), (r[2], r[3])].map(|(x, y)| a.aplicar(x, y));
        let tramo = |v: [f64; 4], n: usize| {
            let tope = (n - 1) as f64;
            let lo = v.iter().copied().fold(f64::MAX, f64::min).clamp(0.0, tope);
            let hi = v.iter().copied().fold(f64::MIN, f64::max).clamp(0.0, tope);
            lo as usize / PIEZA..=hi as usize / PIEZA
        };
        for j in tramo(p.map(|q| q.1), h) {
            for i in tramo(p.map(|q| q.0), w) {
                if std::mem::replace(&mut self.hechas[j * nx + i], true) {
                    continue;
                }
                let (x, y) = (i * PIEZA, j * PIEZA);
                let (x1, y1) = ((x + PIEZA).min(w), (y + PIEZA).min(h));
                let (xa, ya) = (x.saturating_sub(MARGEN), y.saturating_sub(MARGEN));
                let (xb, yb) = ((x1 + MARGEN).min(w), (y1 + MARGEN).min(h));
                let b = blanquear(&self.luma.recorte(xa, ya, xb - xa, yb - ya));
                for f in y..y1 {
                    let o = (f - ya) * (xb - xa) + x - xa;
                    self.plano.datos[f * w + x..f * w + x1]
                        .copy_from_slice(&b.plano.datos[o..o + x1 - x]);
                }
            }
        }
    }
}

impl Suma {
    /// Correlación suave por posición de la carga si el origen está corrido `(px, py)` teselas.
    pub fn suaves(&self, ens: &Ensanchado, px: usize, py: usize) -> Vec<f32> {
        let nf = dct::FRECUENCIAS_MEDIAS.len();
        let mut r = vec![0f32; ens.n_bits + 1];
        for tb in 0..M * M {
            let x = (tb % M + px % M * TESELA_BLOQUES) % M;
            let y = (tb / M + py % M * TESELA_BLOQUES) % M;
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
fn region_central(a: &Proyectiva, g: &PlanoY, lado: usize) -> Option<[f64; 4]> {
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

/// Mínimos cuadrados de las ocho incógnitas de una homografía cercana a la identidad, linealizada:
/// `d(x) = t + D x + x (g . x)`. Pide al menos seis zonas.
fn ajustar_todo(obs: &[[f64; 5]]) -> Option<Proyectiva> {
    if obs.len() < 6 {
        return None;
    }
    let sw: f64 = obs.iter().map(|o| o[4]).sum();
    let media = |k: usize| obs.iter().map(|o| o[k] * o[4]).sum::<f64>() / sw;
    // Centrado y a escala de cientos de píxeles, el sistema queda bien condicionado.
    const L: f64 = 256.0;
    let (mx, my) = (media(0), media(1));
    let mut s = Sistema::nuevo();
    for [x, y, dx, dy, p] in obs {
        let (x, y) = ((x - mx) / L, (y - my) / L);
        s.agregar([1.0, x, y, 0.0, 0.0, 0.0, x * x, x * y], *dx, *p);
        s.agregar([0.0, 0.0, 0.0, 1.0, x, y, x * y, y * y], *dy, *p);
    }
    let v = s.resolver()?;
    let centrar = |x: f64, y: f64| {
        Proyectiva::from(Afin {
            t: [x, y],
            ..Afin::IDENTIDAD
        })
    };
    let d = Proyectiva {
        m: [
            1.0 + v[1] / L,
            v[2] / L,
            v[0],
            v[4] / L,
            1.0 + v[5] / L,
            v[3],
            -v[6] / (L * L),
            -v[7] / (L * L),
            1.0,
        ],
    };
    Some(centrar(mx, my).tras(&d).tras(&centrar(-mx, -my)))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{rng::Rng, LlaveCliente, VersionAlgoritmo};

    /// Una perspectiva mal ajustada puede dejar el horizonte dentro de la región: esos puntos no existen en la
    /// copia y no se leen.
    #[test]
    fn geometrias_con_horizonte_no_leen_fuera() {
        let mut r = Rng::con_semilla(5);
        let mut p = PlanoY::nuevo(96, 80);
        p.datos
            .iter_mut()
            .for_each(|v| *v = r.uniforme() as f32 - 0.5);
        assert_eq!(bilineal(&p, f64::INFINITY, f64::INFINITY), None);
        assert_eq!(bilineal(&p, 1e30, 3.0), None);
        assert!(bilineal(&p, 94.9, 78.9).is_some() && bilineal(&p, 95.0, 1.0).is_none());
        let v = VersionAlgoritmo::ACTUAL;
        let plantilla = Plantilla::de_llave(&LlaveCliente::desde_bytes([1; 32]), v);
        let est = Estimador::nuevo(&plantilla, Parametros::default());
        for _ in 0..300 {
            let mut m = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
            for (i, x) in m[..8].iter_mut().enumerate() {
                *x += (2.0 * r.uniforme() - 1.0) * [0.3, 0.3, 20.0, 0.3, 0.3, 20.0, 0.02, 0.02][i];
            }
            let g = Proyectiva { m };
            let region = [0.0, 0.0, 96.0, 80.0];
            est.plegar(&p, &g, region, 2);
            sumar_region(&[(&p, &p)], &g, region, v.perfil());
        }
    }

    #[test]
    fn un_giro_recto_no_lee_fuera_por_redondeo() {
        let mut p = PlanoY::nuevo(59, 247);
        p.datos.iter_mut().for_each(|v| *v = 1.0);
        let v = VersionAlgoritmo::ACTUAL;
        let plantilla = Plantilla::de_llave(&LlaveCliente::desde_bytes([1; 32]), v);
        let est = Estimador::nuevo(&plantilla, Parametros::default());
        let c = 6.123233995736766e-17;
        let g = Proyectiva::from(Afin {
            m: [c, -1.0, 1.0, c],
            t: [29.0, 123.0],
        });
        let pliegue = est.plegar(&p, &g, [-123.0, -29.0, 123.0, -28.0], 1);
        let (tesela, _, _, n) = &pliegue.zonas[0];
        assert!(*n > 0);
        assert!((tesela.iter().sum::<f32>() - *n as f32).abs() < 1e-3);
    }
}
