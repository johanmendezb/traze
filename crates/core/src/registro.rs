//! Modo informado: registro de la copia contra el original.
//!
//! Geometría de H1: la copia cubre un rectángulo del original (recorte) y puede estar escalada de
//! forma uniforme. Sin escala, el error cuadrático contra el original en **todos** los
//! desplazamientos posibles sale exacto con una FFT (`mapa_error`). Con recorte y escala a la vez
//! (`buscar_escala`) se recorre el ancho original del recorte en baja resolución y se afina por
//! mínimos cuadrados. Nada aquí usa la llave ni datos del ataque: solo la copia y el original.

use crate::{
    fft::{self, Complejo},
    mate,
    remuestreo::{redimensionar_plano, Nucleo},
    PlanoY,
};

/// Rectángulo del original que cubre la copia, en píxeles del original.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometria {
    pub dx: usize,
    pub dy: usize,
    pub ancho: usize,
    pub alto: usize,
}

/// Lado mínimo, en píxeles del original, para intentar un registro.
pub(crate) const LADO_MINIMO: usize = 16;

/// FFT más grande que usa el mapa de error; las copias mayores se registran con una baldosa.
const FFT_MAXIMA: usize = 2048;

/// Esquina y lados de la baldosa de `b` que se correlaciona, cuando no cabe entera.
fn baldosa(b: &PlanoY, rango_x: usize, rango_y: usize) -> (usize, usize, usize, usize) {
    let lado = |largo: usize, rango: usize| {
        let mut n = FFT_MAXIMA;
        while n < 2 * rango {
            n *= 2;
        }
        largo.min(n - rango)
    };
    let (w, h) = (lado(b.ancho, rango_x), lado(b.alto, rango_y));
    let mut mejor = (-1.0, (0, 0));
    // De nueve posiciones, la que tiene más detalle (energía del gradiente submuestreado).
    for j in 0..3 {
        for i in 0..3 {
            let (x0, y0) = ((b.ancho - w) * i / 2, (b.alto - h) * j / 2);
            let mut e = 0f64;
            for y in (y0..y0 + h - 1).step_by(7) {
                for x in (x0..x0 + w - 1).step_by(7) {
                    let v = b.datos[y * b.ancho + x];
                    let gx = b.datos[y * b.ancho + x + 1] - v;
                    let gy = b.datos[(y + 1) * b.ancho + x] - v;
                    e += (gx * gx + gy * gy) as f64;
                }
            }
            if e > mejor.0 {
                mejor = (e, (x0, y0));
            }
        }
    }
    (mejor.1 .0, mejor.1 .1, w, h)
}

/// Error cuadrático medio de `b` contra `a` en cada desplazamiento `(dx, dy)` que la deja entera
/// dentro, de menor a mayor. Devuelve los `k` mejores.
pub(crate) fn mapa_error(a: &PlanoY, b: &PlanoY, k: usize) -> Vec<(f64, (usize, usize))> {
    let _medida = crate::tiempos::alineando();
    if !a.completo() || !b.completo() || b.ancho > a.ancho || b.alto > a.alto {
        return Vec::new();
    }
    let (rx, ry) = (a.ancho - b.ancho, a.alto - b.alto);
    let (tx, ty, tw, th) = baldosa(b, rx, ry);
    let (aw, ah) = (tw + rx, th + ry);
    let (nw, nh) = (aw.next_power_of_two(), ah.next_power_of_two());
    let media = {
        let mut s = 0f64;
        for y in ty..ty + th {
            s += b.datos[y * b.ancho + tx..][..tw]
                .iter()
                .map(|v| *v as f64)
                .sum::<f64>();
        }
        (s / (tw * th) as f64) as f32
    };
    // Las dos señales son reales: van juntas en una sola FFT (a en la parte real, b en la otra).
    let mut z = vec![Complejo::default(); nw * nh];
    let mut eb = 0f64;
    for y in 0..ah {
        let fila = &a.datos[(ty + y) * a.ancho + tx..][..aw];
        for (c, v) in z[y * nw..].iter_mut().zip(fila) {
            c.re = v - media;
        }
    }
    for y in 0..th {
        let fila = &b.datos[(ty + y) * b.ancho + tx..][..tw];
        for (c, v) in z[y * nw..].iter_mut().zip(fila) {
            c.im = v - media;
            eb += (c.im * c.im) as f64;
        }
    }
    // Integral de a^2 para la energía de cada ventana.
    let mut int = vec![0f64; (aw + 1) * (ah + 1)];
    for y in 0..ah {
        let mut s = 0f64;
        for x in 0..aw {
            let v = z[y * nw + x].re as f64;
            s += v * v;
            int[(y + 1) * (aw + 1) + x + 1] = int[y * (aw + 1) + x + 1] + s;
        }
    }
    fft::fft2d(&mut z, nw, nh, false);
    let mut r = vec![Complejo::default(); nw * nh];
    for y in 0..nh {
        for x in 0..nw {
            let p = z[y * nw + x];
            let q = z[((nh - y) % nh) * nw + (nw - x) % nw].conj();
            let fa = Complejo::nuevo((p.re + q.re) * 0.5, (p.im + q.im) * 0.5);
            // fb = (p - q) / 2i
            let fb = Complejo::nuevo((p.im - q.im) * 0.5, (q.re - p.re) * 0.5);
            r[y * nw + x] = fa.por(fb.conj());
        }
    }
    fft::fft2d(&mut r, nw, nh, true);
    let n = (tw * th) as f64;
    let mut v = Vec::with_capacity((rx + 1) * (ry + 1));
    for dy in 0..=ry {
        for dx in 0..=rx {
            let i = |x: usize, y: usize| int[y * (aw + 1) + x];
            let ea = i(dx + tw, dy + th) - i(dx, dy + th) - i(dx + tw, dy) + i(dx, dy);
            let e = (ea + eb - 2.0 * r[dy * nw + dx].re as f64) / n;
            v.push((e.max(0.0), (dx, dy)));
        }
    }
    let orden = |a: &(f64, (usize, usize)), b: &(f64, (usize, usize))| {
        a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
    };
    if v.len() > k {
        v.select_nth_unstable_by(k, orden);
        v.truncate(k);
    }
    v.sort_unstable_by(orden);
    v
}

/// Interpolación bilineal con su gradiente.
#[inline]
fn muestra(p: &PlanoY, x: f64, y: f64) -> Option<(f64, f64, f64)> {
    if !(x >= 0.0 && y >= 0.0 && x < p.ancho as f64 - 1.0 && y < p.alto as f64 - 1.0) {
        return None;
    }
    let (ix, iy) = (x as usize, y as usize);
    let (fx, fy) = (x - ix as f64, y - iy as f64);
    let i = iy * p.ancho + ix;
    let (a, b) = (p.datos[i] as f64, p.datos[i + 1] as f64);
    let (c, d) = (p.datos[i + p.ancho] as f64, p.datos[i + p.ancho + 1] as f64);
    let (ar, ab) = (a + (b - a) * fx, c + (d - c) * fx);
    let gx = (b - a) * (1.0 - fy) + (d - c) * fy;
    Some((ar + (ab - ar) * fy, gx, ab - ar))
}

/// Rectángulo con esquina y ancho reales; el alto sale de la proporción de la copia.
#[derive(Clone, Copy, Debug)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
}

/// Gauss-Newton con amortiguación sobre (x, y, ancho). `o` y `c` son versiones reducidas del
/// original y de la copia; `rect` va en píxeles del original completo y `q` lo lleva a los de `o`.
fn afinar(o: &PlanoY, c: &PlanoY, mut rect: Rect, q: (f64, f64), proporcion: f64) -> (f64, Rect) {
    let paso = (((c.ancho * c.alto) as f64 / 20_000.0).sqrt() as usize).max(1);
    let evaluar = |r: Rect| {
        let mut h = [[0f64; 4]; 3];
        let (mut e, mut n) = (0f64, 0usize);
        for yy in (paso / 2..c.alto).step_by(paso) {
            let v = (yy as f64 + 0.5) / c.alto as f64;
            let y = (r.y + v * r.w * proporcion) * q.1 - 0.5;
            for xx in (paso / 2..c.ancho).step_by(paso) {
                let u = (xx as f64 + 0.5) / c.ancho as f64;
                let x = (r.x + u * r.w) * q.0 - 0.5;
                let Some((m, gx, gy)) = muestra(o, x, y) else {
                    continue;
                };
                let d = c.datos[yy * c.ancho + xx] as f64 - m;
                let j = [gx * q.0, gy * q.1, gx * q.0 * u + gy * q.1 * v * proporcion];
                for a in 0..3 {
                    for b in 0..3 {
                        h[a][b] += j[a] * j[b];
                    }
                    h[a][3] += j[a] * d;
                }
                e += d * d;
                n += 1;
            }
        }
        (if n < 64 { f64::INFINITY } else { e / n as f64 }, h)
    };
    let (mut error, mut h) = evaluar(rect);
    let mut lambda = 1e-3;
    for _ in 0..25 {
        let mut m = h;
        for a in 0..3 {
            m[a][a] = m[a][a] * (1.0 + lambda) + 1e-9;
        }
        // Eliminación de Gauss con matriz simétrica definida positiva: sin pivoteo.
        for a in 0..3 {
            for b in 0..3 {
                if a != b {
                    let f = m[b][a] / m[a][a];
                    for k in a..4 {
                        m[b][k] -= f * m[a][k];
                    }
                }
            }
        }
        let p = [m[0][3] / m[0][0], m[1][3] / m[1][1], m[2][3] / m[2][2]];
        let nuevo = Rect {
            x: rect.x + p[0],
            y: rect.y + p[1],
            w: rect.w + p[2],
        };
        let (e, hn) = evaluar(nuevo);
        if e < error && nuevo.w > 1.0 {
            let fin = error - e < 1e-6 * error && p.iter().all(|v| v.abs() < 0.01);
            (rect, error, h) = (nuevo, e, hn);
            lambda = (lambda * 0.2).max(1e-9);
            if fin {
                break;
            }
        } else {
            lambda *= 10.0;
            if lambda > 1e8 {
                break;
            }
        }
    }
    (error, rect)
}

/// Lado largo de la primera pasada de la búsqueda de escala y de la del refinamiento.
const LADO_GRUESO: f64 = 128.0;
const LADO_FINO: f64 = 1024.0;
/// La copia puede venir ampliada hasta este factor.
const AMPLIACION_MAXIMA: f64 = 2.2;
const ARRANQUES: usize = 6;

/// Recorte y escala a la vez: anchos y altos del original que puede cubrir la copia, de mejor a
/// peor, con el error cuadrático medio de cada uno.
pub(crate) fn buscar_escala(copia: &PlanoY, original: &PlanoY) -> Vec<(f64, Geometria)> {
    let _medida = crate::tiempos::alineando();
    let (w, h) = (original.ancho as f64, original.alto as f64);
    let proporcion = copia.alto as f64 / copia.ancho as f64;
    let reducir = |p: &PlanoY, q: f64| {
        let f = |n: usize| ((n as f64 / q).round() as usize).max(8);
        redimensionar_plano(p, f(p.ancho), f(p.alto), Nucleo::Triangular)
    };
    let q = (w.max(h) / LADO_GRUESO).max(1.0);
    let og = reducir(original, q);
    // Ancho mayor posible sin salirse por ningún lado.
    let w_max = w.min((h + 0.5) / proporcion);
    let w_min = (copia.ancho as f64 / AMPLIACION_MAXIMA).max(LADO_MINIMO as f64);
    // Copia prerreducida para que cada paso de la búsqueda sea barato.
    let cg = reducir(copia, (copia.ancho as f64 * q / (2.0 * w_max)).max(1.0));
    let mut gruesos: Vec<(f64, Rect)> = Vec::new();
    let mut wl = (w_min / q).ceil().max(8.0) as usize;
    while wl as f64 * q <= w_max + 0.5 * q && wl <= og.ancho {
        let hl = ((wl as f64 * proporcion).round() as usize).clamp(1, og.alto);
        if hl >= 8 {
            let c = redimensionar_plano(&cg, wl, hl, Nucleo::Triangular);
            if let Some((e, (dx, dy))) = mapa_error(&og, &c, 1).first() {
                gruesos.push((
                    *e,
                    Rect {
                        x: *dx as f64 * w / og.ancho as f64,
                        y: *dy as f64 * h / og.alto as f64,
                        w: wl as f64 * w / og.ancho as f64,
                    },
                ));
            }
        }
        wl += 1 + wl / 80;
    }
    gruesos.sort_by(|a, b| a.0.total_cmp(&b.0));
    gruesos.truncate(ARRANQUES);
    let mut finos: Vec<(f64, Rect)> = Vec::new();
    for lado in [2.0 * LADO_GRUESO, LADO_FINO] {
        let qf = (w.max(h) / lado).max(1.0);
        let o = reducir(original, qf);
        let escala = (o.ancho as f64 / w, o.alto as f64 / h);
        finos = gruesos
            .iter()
            .map(|(_, r)| {
                let n = |v: f64| (v.round() as usize).max(8);
                let c = redimensionar_plano(
                    copia,
                    n(r.w * escala.0).min(copia.ancho),
                    n(r.w * proporcion * escala.1).min(copia.alto),
                    Nucleo::Triangular,
                );
                afinar(&o, &c, *r, escala, proporcion)
            })
            .collect();
        finos.sort_by(|a, b| a.0.total_cmp(&b.0));
        if qf <= 1.0 {
            break;
        }
        finos.truncate(3);
        gruesos.clone_from(&finos);
    }
    let mut out: Vec<(f64, Geometria)> = Vec::new();
    for (e, r) in finos {
        let Some(g) = a_geometria(r, proporcion, original) else {
            continue;
        };
        if !e.is_finite() {
            continue;
        }
        if !out.iter().any(|(_, v)| *v == g) {
            out.push((e, g));
        }
    }
    out
}

/// Lado de la baldosa del espectro.
const LADO_ESPECTRO: usize = 256;

/// Logaritmo del espectro de potencia, promediado sobre hasta 16 baldosas con ventana de Hann. No
/// depende de la traslación: solo la escala lo cambia.
fn espectro_medio(p: &PlanoY) -> Vec<f32> {
    const N: usize = LADO_ESPECTRO;
    let hann: Vec<f32> = (0..N)
        .map(|i| {
            let t = 2.0 * std::f64::consts::PI * (i as f64 + 0.5) / N as f64;
            (0.5 - 0.5 * mate::coseno(t)) as f32
        })
        .collect();
    let (nx, ny) = ((p.ancho / N).clamp(1, 4), (p.alto / N).clamp(1, 4));
    let sitio = |i: usize, n: usize, largo: usize| (largo - N) * (2 * i + 1) / (2 * n);
    let mut suma = vec![0f64; N * N];
    for j in 0..ny {
        for i in 0..nx {
            let b = p.recorte(sitio(i, nx, p.ancho), sitio(j, ny, p.alto), N, N);
            let m = b.datos.iter().sum::<f32>() / (N * N) as f32;
            let mut z: Vec<Complejo> = b
                .datos
                .iter()
                .enumerate()
                .map(|(k, v)| Complejo::nuevo((v - m) * hann[k % N] * hann[k / N], 0.0))
                .collect();
            fft::fft2d(&mut z, N, N, false);
            for (s, c) in suma.iter_mut().zip(&z) {
                *s += (c.re * c.re + c.im * c.im) as f64;
            }
        }
    }
    let piso = 1e-6 * suma.iter().sum::<f64>() / suma.len() as f64 + 1e-9;
    suma.iter().map(|v| mate::ln(v + piso) as f32).collect()
}

/// Parecido (correlación) entre los dos espectros si la copia mide `s` veces el original.
fn parecido_espectral(o: &[f32], c: &[f32], s: f64) -> f64 {
    const N: usize = LADO_ESPECTRO;
    let tope = 0.4 * N as f64 * s.min(1.0);
    let leer = |fx: f64, fy: f64| {
        let (x, y) = (fx.rem_euclid(N as f64), fy.rem_euclid(N as f64));
        let (ix, iy) = (x as usize, y as usize);
        let (tx, ty) = ((x - ix as f64) as f32, (y - iy as f64) as f32);
        let v = |i: usize, j: usize| c[(j % N) * N + i % N];
        let a = v(ix, iy) * (1.0 - tx) + v(ix + 1, iy) * tx;
        let b = v(ix, iy + 1) * (1.0 - tx) + v(ix + 1, iy + 1) * tx;
        (a * (1.0 - ty) + b * ty) as f64
    };
    let (mut n, mut a, mut b, mut aa, mut bb, mut ab) = (0f64, 0f64, 0f64, 0f64, 0f64, 0f64);
    let t = tope as i64;
    for fy in -t..=t {
        for fx in 0..=t {
            if fx * fx + fy * fy < 16 {
                continue; // muy bajas: solo dicen cómo es la ventana
            }
            let u = o[fy.rem_euclid(N as i64) as usize * N + fx as usize] as f64;
            // Un ciclo ocupa `s` veces más píxeles en la copia: la frecuencia se divide por `s`.
            let v = leer(fx as f64 / s, fy as f64 / s);
            n += 1.0;
            a += u;
            b += v;
            aa += u * u;
            bb += v * v;
            ab += u * v;
        }
    }
    let d = ((aa - a * a / n) * (bb - b * b / n)).max(1e-12).sqrt();
    (ab - a * b / n) / d
}

/// Segunda vía para recorte y escala en imágenes grandes de textura fina, que desaparece en la
/// baja resolución de [`buscar_escala`]: la escala sale de comparar los espectros, la posición de
/// una baldosa a resolución completa y el tamaño exacto de afinar esa baldosa.
pub(crate) fn buscar_escala_espectral(copia: &PlanoY, original: &PlanoY) -> Vec<(f64, Geometria)> {
    let _medida = crate::tiempos::alineando();
    let lado = |p: &PlanoY| p.ancho.min(p.alto);
    // En imágenes pequeñas la primera vía ya ve todo el detalle y esta solo gastaría tiempo.
    let largo = original.ancho.max(original.alto) as f64;
    let chica = |p: &PlanoY| lado(p) < LADO_ESPECTRO;
    if chica(copia) || chica(original) || largo < 4.0 * LADO_GRUESO {
        return Vec::new();
    }
    let (w, h) = (original.ancho as f64, original.alto as f64);
    let (cw, ch) = (copia.ancho as f64, copia.alto as f64);
    let (eo, ec) = (espectro_medio(original), espectro_medio(copia));
    let mut s = (cw / w).max((ch - 0.5) / h);
    let mut escalas: Vec<(f64, f64)> = Vec::new();
    while s <= AMPLIACION_MAXIMA {
        escalas.push((parecido_espectral(&eo, &ec, s), s));
        s *= 1.003;
    }
    escalas.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut elegidas: Vec<f64> = Vec::new();
    for (_, s) in escalas {
        if elegidas.len() < 3 && elegidas.iter().all(|e| (e / s - 1.0).abs() > 0.007) {
            elegidas.push(s);
        }
    }
    let mut out: Vec<(f64, Geometria)> = Vec::new();
    for s0 in elegidas {
        let mut mejor: Option<(f64, Rect)> = None;
        for paso in -3..=3 {
            let s = s0 * (1.0 + 0.001 * paso as f64);
            let (gw, gh) = ((cw / s).min(w), (ch / s).min(h));
            let (rx, ry) = ((w - gw) as usize, (h - gh) as usize);
            // Baldosa central de la copia que, con el rango de desplazamientos, cabe en la FFT.
            let n = (rx.max(ry) + 256).next_power_of_two().max(512);
            let t = (n - rx.max(ry)).min(512).min((gw.min(gh)) as usize);
            let tc = ((t as f64 * s).round() as usize).min(lado(copia));
            let (x0, y0) = ((copia.ancho - tc) / 2, (copia.alto - tc) / 2);
            let z = redimensionar_plano(&copia.recorte(x0, y0, tc, tc), t, t, Nucleo::Triangular);
            let (ox, oy) = ((x0 as f64 / s) as usize, (y0 as f64 / s) as usize);
            let (aw, ah) = (
                (t + rx + 1).min(original.ancho - ox.min(original.ancho)),
                (t + ry + 1).min(original.alto - oy.min(original.alto)),
            );
            if aw < t || ah < t {
                continue;
            }
            let region = original.recorte(ox, oy, aw, ah);
            let Some((_, (dx, dy))) = mapa_error(&region, &z, 1).first().copied() else {
                continue;
            };
            let inicial = Rect {
                x: dx as f64,
                y: dy as f64,
                w: tc as f64 / s,
            };
            let (e, r) = afinar(&region, &z, inicial, (1.0, 1.0), 1.0);
            if mejor.is_none_or(|(m, _)| e < m) {
                // De la baldosa a la copia entera.
                let k = r.w / tc as f64;
                let entera = Rect {
                    x: ox as f64 + r.x - x0 as f64 * k,
                    y: oy as f64 + r.y - y0 as f64 * k,
                    w: cw * k,
                };
                mejor = Some((e, entera));
            }
        }
        if let Some((e, r)) = mejor {
            if let Some(g) = a_geometria(r, ch / cw, original) {
                out.push((e, g));
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Redondea a píxeles y mete el rectángulo en el original. `None` si no es utilizable.
fn a_geometria(r: Rect, proporcion: f64, original: &PlanoY) -> Option<Geometria> {
    let (ancho, alto) = (r.w.round(), (r.w * proporcion).round());
    let utilizable = |v: f64| v.is_finite() && v >= LADO_MINIMO as f64;
    if !utilizable(ancho) || !utilizable(alto) {
        return None;
    }
    let ancho = (ancho as usize).min(original.ancho);
    let alto = (alto as usize).min(original.alto);
    Some(Geometria {
        dx: (r.x.round().max(0.0) as usize).min(original.ancho - ancho),
        dy: (r.y.round().max(0.0) as usize).min(original.alto - alto),
        ancho,
        alto,
    })
}

/// Lleva al original la misma geometría que sufrió la copia y vuelve: recorta, escala al tamaño de
/// la copia y deshace la escala igual que con ella. Así el residuo no arrastra el detalle que el
/// original pierde al escalarse. El núcleo del ataque no se conoce: se elige el que mejor explica
/// la copia.
pub(crate) fn referencia(original: &PlanoY, copia: &PlanoY, g: Geometria) -> PlanoY {
    let _medida = crate::tiempos::alineando();
    let base = original.recorte(g.dx, g.dy, g.ancho, g.alto);
    let candidatos = Nucleo::TODOS.map(|n| {
        let r = redimensionar_plano(&base, copia.ancho, copia.alto, n);
        let e: f64 = r
            .datos
            .iter()
            .zip(&copia.datos)
            .map(|(a, b)| ((a - b) * (a - b)) as f64)
            .sum();
        (e, r)
    });
    let mejor = candidatos
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, r)| r)
        .unwrap_or(base);
    redimensionar_plano(&mejor, g.ancho, g.alto, Nucleo::Triangular)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{metricas, propiedad, prueba::*, rng::Rng};

    fn escena(w: usize, h: usize, s: u64) -> PlanoY {
        let mut r = Rng::con_semilla(s);
        let mut y = PlanoY::nuevo(w, h);
        for yy in 0..h {
            for xx in 0..w {
                y.datos[yy * w + xx] = 128.0
                    + 40.0
                        * ((xx as f32) / 9.0 + (yy as f32) / 40.0).sin()
                        * ((yy as f32) / 13.0).cos()
                    + (xx * yy) as f32 / 400.0
                    + 10.0 * r.uniforme() as f32;
            }
        }
        y
    }

    #[test]
    fn recorte_exacto_en_mil_casos() {
        let o = escena(96, 80, 1);
        propiedad!(
            "registro recorte",
            1000,
            |g| (
                (g.entero(16, 96) as usize, g.entero(16, 80) as usize),
                g.entero(0, 1 << 30)
            ),
            |&((w, h), s): &((usize, usize), u64)| {
                if w < 16 || h < 16 {
                    return Ok(());
                }
                let dx = s as usize % (97 - w);
                let dy = (s as usize / 97) % (81 - h);
                let (e, d) = mapa_error(&o, &o.recorte(dx, dy, w, h), 1)[0];
                exigir(
                    d == (dx, dy) && e < 0.05,
                    &format!("encontró {d:?} con error {e}, era ({dx}, {dy})"),
                )
            }
        );
    }

    #[test]
    fn mapa_igual_a_la_cuenta_directa() {
        let a = escena(40, 36, 2);
        let b = escena(30, 21, 3);
        for (e, (dx, dy)) in mapa_error(&a, &b, usize::MAX) {
            let r = a.recorte(dx, dy, 30, 21);
            let d: f64 = r
                .datos
                .iter()
                .zip(&b.datos)
                .map(|(x, y)| ((x - y) * (x - y)) as f64)
                .sum::<f64>()
                / 630.0;
            assert!((d - e).abs() < 1e-2 * (1.0 + d), "{d} {e}");
        }
    }

    #[test]
    fn copia_grande_usa_baldosa() {
        let o = escena(2300, 200, 4);
        let (e, d) = mapa_error(&o, &o.recorte(140, 9, 2120, 180), 1)[0];
        assert_eq!(d, (140, 9));
        assert!(e < 0.05);
    }

    #[test]
    fn escala_con_recorte_bajo_uno_por_ciento() {
        let mut r = Rng::con_semilla(5);
        let (mut bien, n) = (0, 60);
        for i in 0..n {
            let o = escena(256, 224, 100 + i);
            let f = 0.5 + 1.5 * r.uniforme();
            let (w, h) = (
                160 + (r.siguiente() % 90) as usize,
                150 + (r.siguiente() % 70) as usize,
            );
            let (dx, dy) = (
                (r.siguiente() % (257 - w as u64)) as usize,
                (r.siguiente() % (225 - h as u64)) as usize,
            );
            let c = redimensionar_plano(
                &o.recorte(dx, dy, w, h),
                (w as f64 * f).round() as usize,
                (h as f64 * f).round() as usize,
                Nucleo::Bicubico,
            );
            let g = buscar_escala(&c, &o)[0].1;
            let cerca = |a: usize, b: usize| a.abs_diff(b) <= 1;
            if cerca(g.ancho, w) && cerca(g.alto, h) && cerca(g.dx, dx) && cerca(g.dy, dy) {
                bien += 1;
            }
        }
        assert!(bien * 100 >= 99 * n, "{bien} de {n}");
    }

    /// Textura fina con recorte y escala en una imagen grande: la vía de baja resolución la pierde.
    #[test]
    fn textura_fina_grande_por_espectro() {
        for i in 0..4u64 {
            let mut r = Rng::con_semilla(40 + i);
            let ondas: Vec<[f64; 3]> = (0..4)
                .map(|_| {
                    let (s, c) = mate::seno_coseno(3.0 * r.uniforme());
                    let k = 2.0 * std::f64::consts::PI / (2.5 + 9.0 * r.uniforme());
                    [k * c, k * s, 6.0 * r.uniforme()]
                })
                .collect();
            let mut o = PlanoY::nuevo(1100, 900);
            for (j, v) in o.datos.iter_mut().enumerate() {
                let (x, y) = ((j % 1100) as f64, (j / 1100) as f64);
                let t: f64 = ondas
                    .iter()
                    .map(|w| mate::seno(w[0] * x + w[1] * y + w[2]))
                    .sum();
                *v = (128.0 + 20.0 * t + 6.0 * mate::gauss(&mut r)) as f32;
            }
            let f = [0.75, 0.6, 1.3, 1.9][i as usize];
            let c = redimensionar_plano(
                &o.recorte(100, 37, 953, 779),
                (953.0 * f) as usize,
                (779.0 * f) as usize,
                Nucleo::Lanczos3,
            );
            let g = buscar_escala_espectral(&c, &o)[0].1;
            // La posición puede caer en otro período de la textura; la fija el repaso a tamaño
            // completo que hace el detector.
            assert!(g.ancho.abs_diff(953) <= 2, "{f}: {g:?}");
            let z = redimensionar_plano(&c, 953, 779, Nucleo::Triangular);
            assert_eq!(mapa_error(&o, &z, 1)[0].1, (100, 37));
        }
    }

    #[test]
    fn realinear_tras_escala_pasa_30_db() {
        let o = escena(200, 160, 6);
        let c = redimensionar_plano(&o, 150, 120, Nucleo::Lanczos3);
        let z = redimensionar_plano(&c, 200, 160, Nucleo::Triangular);
        let g = Geometria {
            dx: 0,
            dy: 0,
            ancho: 200,
            alto: 160,
        };
        assert!(metricas::psnr(&o, &z) > 30.0);
        assert!(metricas::psnr(&referencia(&o, &c, g), &z) > 60.0);
    }
}
