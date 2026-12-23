//! Modo informado: registro de la copia contra el original por correlación de fase.
//!
//! En H1 la geometría que se busca es escala uniforme más traslación (recorte). La escala se
//! propone a partir de las dimensiones de la copia (una copia escalada conserva la proporción del
//! original); como un recorte centrado también conserva la proporción, se prueban las dos hipótesis
//! (escala 1 y escala por dimensiones) y se queda la que deja menos error contra el original. La
//! combinación de escala y recorte a la vez requiere la plantilla log-polar de H2.

use crate::{
    fft::{self, Complejo},
    plantilla::Geometria,
    remuestreo, PlanoY,
};

fn media_finita(d: &[f32]) -> f32 {
    let (s, n) = d
        .iter()
        .filter(|v| v.is_finite())
        .fold((0f64, 0usize), |(s, n), &v| (s + v as f64, n + 1));
    if n == 0 {
        0.0
    } else {
        (s / n as f64) as f32
    }
}

/// Ventana de Tukey: 1 en el centro y caída de coseno en los `borde` píxeles de cada lado. Quita
/// el salto artificial que deja el relleno con ceros, que en imágenes suaves domina la correlación.
fn ventana(n: usize, borde: usize) -> Vec<f32> {
    let b = borde.min(n / 4).max(1);
    (0..n)
        .map(|i| {
            let d = i.min(n - 1 - i);
            if d >= b {
                1.0
            } else {
                0.5 - 0.5 * (std::f32::consts::PI * (d as f32 + 0.5) / b as f32).cos()
            }
        })
        .collect()
}

/// Los `k` picos más altos de la correlación de fase como desplazamientos `(dx, dy)` tales que
/// `b(x, y) ~ a(x + dx, y + dy)`, de mayor a menor.
pub fn correlacion_fase_picos(a: &PlanoY, b: &PlanoY, k: usize) -> Vec<(isize, isize, f32)> {
    let nw = a.ancho.max(b.ancho).next_power_of_two();
    let nh = a.alto.max(b.alto).next_power_of_two();
    let llenar = |p: &PlanoY| {
        let m = media_finita(&p.datos);
        let (vx, vy) = (ventana(p.ancho, 16), ventana(p.alto, 16));
        let mut v = vec![Complejo::default(); nw * nh];
        for y in 0..p.alto {
            for x in 0..p.ancho {
                let d = p.datos[y * p.ancho + x];
                v[y * nw + x].re = if d.is_finite() {
                    (d - m) * vx[x] * vy[y]
                } else {
                    0.0
                };
            }
        }
        fft::fft2d(&mut v, nw, nh, false);
        v
    };
    let fa = llenar(a);
    let fb = llenar(b);
    let mut r: Vec<Complejo> = fa
        .iter()
        .zip(&fb)
        .map(|(x, y)| {
            let p = x.por(y.conj());
            let n = p.norma() + 1e-9;
            Complejo::nuevo(p.re / n, p.im / n)
        })
        .collect();
    fft::fft2d(&mut r, nw, nh, true);
    let mut picos: Vec<(usize, f32)> = Vec::with_capacity(k + 1);
    for (i, c) in r.iter().enumerate() {
        if picos.len() < k || c.re > picos[picos.len() - 1].1 {
            let pos = picos.iter().position(|p| c.re > p.1).unwrap_or(picos.len());
            picos.insert(pos, (i, c.re));
            picos.truncate(k);
        }
    }
    let lim_x = a.ancho as isize + (nw - a.ancho.max(b.ancho)) as isize / 2 + 1;
    let lim_y = a.alto as isize + (nh - a.alto.max(b.alto)) as isize / 2 + 1;
    picos
        .into_iter()
        .map(|(i, v)| {
            let (mut dx, mut dy) = ((i % nw) as isize, (i / nw) as isize);
            if dx + b.ancho as isize > lim_x {
                dx -= nw as isize;
            }
            if dy + b.alto as isize > lim_y {
                dy -= nh as isize;
            }
            (dx, dy, v)
        })
        .collect()
}

/// El pico más alto de la correlación de fase.
pub fn correlacion_fase(a: &PlanoY, b: &PlanoY) -> (isize, isize, f32) {
    correlacion_fase_picos(a, b, 1)[0]
}

/// Picos de correlación de fase que se verifican por error contra el original.
const PICOS_CANDIDATOS: usize = 8;

fn tamano_sin_escala(w: usize, h: usize, escala: f32) -> (usize, usize) {
    (
        ((w as f32 / escala).round() as usize).max(1),
        ((h as f32 / escala).round() as usize).max(1),
    )
}

/// Error cuadrático medio normalizado de `b` contra `a` desplazado `(dx, dy)` sobre el solape.
pub fn error_normalizado(a: &PlanoY, b: &PlanoY, dx: isize, dy: isize) -> f64 {
    let (mut s, mut sa, mut sa2, mut n) = (0f64, 0f64, 0f64, 0usize);
    for y in 0..b.alto {
        let ya = y as isize + dy;
        if ya < 0 || ya >= a.alto as isize {
            continue;
        }
        for x in 0..b.ancho {
            let xa = x as isize + dx;
            if xa < 0 || xa >= a.ancho as isize {
                continue;
            }
            let va = a.datos[ya as usize * a.ancho + xa as usize] as f64;
            let vb = b.datos[y * b.ancho + x] as f64;
            if !va.is_finite() || !vb.is_finite() {
                continue;
            }
            s += (va - vb) * (va - vb);
            sa += va;
            sa2 += va * va;
            n += 1;
        }
    }
    if n < 256 {
        return f64::INFINITY;
    }
    let var = (sa2 / n as f64 - (sa / n as f64).powi(2)).max(1.0);
    s / n as f64 / var
}

pub fn registrar(sospechosa: &PlanoY, original: &PlanoY) -> Option<Geometria> {
    if sospechosa.ancho < 16 || sospechosa.alto < 16 {
        return None;
    }
    let sx = sospechosa.ancho as f32 / original.ancho as f32;
    let sy = sospechosa.alto as f32 / original.alto as f32;
    let mut escalas = vec![1.0f32];
    if (sx - sy).abs() < 0.02 && ((sx + sy) / 2.0 - 1.0).abs() > 0.005 {
        escalas.push((sx + sy) / 2.0);
    }
    let mut mejor: Option<(f64, Geometria)> = None;
    for s in escalas {
        let (w, h) = tamano_sin_escala(sospechosa.ancho, sospechosa.alto, s);
        if w > original.ancho + 1 || h > original.alto + 1 {
            continue;
        }
        let z = if s == 1.0 {
            sospechosa.clone()
        } else {
            remuestreo::redimensionar_plano(sospechosa, w, h)
        };
        // Candidatos: picos de la correlación de fase, más el desplazamiento nulo (una copia del
        // mismo tamaño casi siempre está en su sitio, y en imágenes planas tras JPEG fuerte la
        // correlación de fase no tiene estructura de la que agarrarse).
        let mut candidatos: Vec<(isize, isize)> =
            correlacion_fase_picos(original, &z, PICOS_CANDIDATOS)
                .into_iter()
                .map(|(dx, dy, _)| (dx, dy))
                .collect();
        candidatos.push((0, 0));
        // Modelo de H1: la copia (ya sin escala) cae entera dentro del original. Los
        // desplazamientos que la sacan más de un píxel se descartan; con solapes pequeños el error
        // sale bajo por azar y el registro se equivoca.
        let (max_x, max_y) = (
            original.ancho as isize - z.ancho as isize,
            original.alto as isize - z.alto as isize,
        );
        let valido =
            |d: &(isize, isize)| d.0 >= -1 && d.1 >= -1 && d.0 <= max_x + 1 && d.1 <= max_y + 1;
        candidatos.retain(valido);
        // Refinamiento de un píxel alrededor del mejor candidato inicial.
        let mejor_inicial = candidatos
            .iter()
            .copied()
            .min_by(|a, b| {
                error_normalizado(original, &z, a.0, a.1)
                    .total_cmp(&error_normalizado(original, &z, b.0, b.1))
            })
            .unwrap_or((0, 0));
        for ddy in -1..=1 {
            for ddx in -1..=1 {
                let c = (mejor_inicial.0 + ddx, mejor_inicial.1 + ddy);
                if (ddx != 0 || ddy != 0) && valido(&c) {
                    candidatos.push(c);
                }
            }
        }
        for (dx, dy) in candidatos {
            let e = error_normalizado(original, &z, dx, dy);
            let g = Geometria {
                escala: s,
                rotacion_grados: 0.0,
                dx: dx as f32,
                dy: dy as f32,
            };
            if e.is_finite() && mejor.as_ref().map_or(true, |(m, _)| e < *m) {
                mejor = Some((e, g));
            }
        }
    }
    mejor.map(|(_, g)| g)
}

/// Deshace la geometría estimada para volver a la rejilla del original. Los píxeles del original
/// que la copia no cubre quedan como `NaN`.
pub fn realinear(y: &PlanoY, g: Geometria, ancho: usize, alto: usize) -> PlanoY {
    let z = if g.escala == 1.0 {
        y.clone()
    } else {
        let (w, h) = tamano_sin_escala(y.ancho, y.alto, g.escala);
        remuestreo::redimensionar_plano(y, w, h)
    };
    let (dx, dy) = (g.dx.round() as isize, g.dy.round() as isize);
    let mut out = PlanoY {
        ancho,
        alto,
        datos: vec![f32::NAN; ancho * alto],
    };
    for yy in 0..alto {
        let ys = yy as isize - dy;
        if ys < 0 || ys >= z.alto as isize {
            continue;
        }
        for xx in 0..ancho {
            let xs = xx as isize - dx;
            if xs < 0 || xs >= z.ancho as isize {
                continue;
            }
            out.datos[yy * ancho + xx] = z.datos[ys as usize * z.ancho + xs as usize];
        }
    }
    out
}

/// Aplica al original la misma geometría que sufrió la copia (escala y luego recorte), para que al
/// realinear los dos pasen por los mismos remuestreos y el residuo no arrastre la pérdida de
/// detalle del original.
pub fn degradar(original: &PlanoY, g: Geometria, ancho: usize, alto: usize) -> PlanoY {
    let esc = if g.escala == 1.0 {
        original.clone()
    } else {
        let w = ((original.ancho as f32 * g.escala).round() as usize).max(1);
        let h = ((original.alto as f32 * g.escala).round() as usize).max(1);
        remuestreo::redimensionar_plano(original, w, h)
    };
    let (ox, oy) = (
        (g.dx * g.escala).round() as isize,
        (g.dy * g.escala).round() as isize,
    );
    let mut out = PlanoY {
        ancho,
        alto,
        datos: vec![f32::NAN; ancho * alto],
    };
    for yy in 0..alto {
        let ys = yy as isize + oy;
        if ys < 0 || ys >= esc.alto as isize {
            continue;
        }
        for xx in 0..ancho {
            let xs = xx as isize + ox;
            if xs < 0 || xs >= esc.ancho as isize {
                continue;
            }
            out.datos[yy * ancho + xx] = esc.datos[ys as usize * esc.ancho + xs as usize];
        }
    }
    out
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::rng::Rng;

    fn escena(w: usize, h: usize) -> PlanoY {
        let mut r = Rng::con_semilla(77);
        let mut y = PlanoY::nuevo(w, h);
        for yy in 0..h {
            for xx in 0..w {
                y.datos[yy * w + xx] = 128.0
                    + 40.0 * ((xx as f32) / 9.0).sin() * ((yy as f32) / 13.0).cos()
                    + 20.0 * r.uniforme() as f32;
            }
        }
        y
    }

    fn recortar(y: &PlanoY, x0: usize, y0: usize, w: usize, h: usize) -> PlanoY {
        let mut o = PlanoY::nuevo(w, h);
        for yy in 0..h {
            for xx in 0..w {
                o.datos[yy * w + xx] = y.datos[(yy + y0) * y.ancho + xx + x0];
            }
        }
        o
    }

    #[test]
    fn encuentra_recorte() {
        let o = escena(128, 96);
        let c = recortar(&o, 13, 21, 90, 60);
        let g = registrar(&c, &o).unwrap();
        assert_eq!((g.escala, g.dx, g.dy), (1.0, 13.0, 21.0));
        let r = realinear(&c, g, 128, 96);
        assert_eq!(r.datos[21 * 128 + 13], o.datos[21 * 128 + 13]);
        assert!(r.datos[0].is_nan());
    }

    #[test]
    fn encuentra_escala() {
        let o = escena(128, 128);
        for s in [0.5f32, 0.75, 1.5, 2.0] {
            let n = (128.0 * s) as usize;
            let c = remuestreo::redimensionar_plano(&o, n, n);
            let g = registrar(&c, &o).unwrap();
            assert!((g.escala - s).abs() < 1e-3, "escala {}", g.escala);
            assert_eq!((g.dx, g.dy), (0.0, 0.0));
        }
    }

    #[test]
    fn degradar_reproduce_el_recorte() {
        let o = escena(64, 64);
        let g = Geometria {
            escala: 1.0,
            rotacion_grados: 0.0,
            dx: 5.0,
            dy: 7.0,
        };
        let d = degradar(&o, g, 30, 20);
        assert_eq!(d, recortar(&o, 5, 7, 30, 20));
    }
}
