//! Prototipo de E8 para H3: Tardos simétrico sobre salida suave, sin imagen (E8-T010, E8-T011).
//!
//! Compara repartos de probabilidades, longitudes y tres formas de puntuar con el ruido por posición
//! que se midió en H2. Solo usa semillas de calibración.
//!
//! `cargo run --release -p traze-bench --example prototipo_tardos -- [pruebas]`

#![allow(clippy::needless_range_loop)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use traze_core::{mate::gauss, rng::Rng};

const SEMILLA: u64 = 0xCA11_B000_0000_E810;
const N: usize = 1000;

#[derive(Clone, Copy, Debug)]
enum Reparto {
    /// Todas las posiciones con probabilidad 1/2.
    Medio,
    /// Arcoseno recortada a [t, 1 - t].
    Arcoseno(f64),
}

#[derive(Clone, Copy, Debug)]
enum Mezcla {
    /// Pesos del promedio (uno solo: copia única).
    Pesos(&'static [f64]),
    /// Cada posición lleva una sola copia.
    Regiones(usize),
    /// Estrategias por símbolo, fuera de la tabla: la minoría, y siempre el máximo.
    Minoria(usize),
    Maximo(usize),
}

impl Mezcla {
    fn copias(self) -> usize {
        match self {
            Mezcla::Pesos(p) => p.len(),
            Mezcla::Regiones(c) | Mezcla::Minoria(c) | Mezcla::Maximo(c) => c,
        }
    }
    fn valor(self, x: &[bool], r: &mut Rng) -> f64 {
        let s = |b: bool| if b { 1.0 } else { -1.0 };
        let unos = x.iter().filter(|b| **b).count();
        match self {
            Mezcla::Pesos(p) => p.iter().zip(x).map(|(w, b)| w * s(*b)).sum(),
            Mezcla::Regiones(c) => s(x[(r.siguiente() % c as u64) as usize]),
            Mezcla::Minoria(c) => s(if unos == 0 || unos == c {
                unos == c
            } else {
                2 * unos < c
            }),
            Mezcla::Maximo(_) => s(unos > 0),
        }
    }
}

fn umbral(h: f64) -> f64 {
    (2.0 * (1024.0 * h / 2.5e-4).ln()).sqrt()
}

/// Verosimilitud de la salida `z` por valor del comprador, con `c` copias promediadas, amplitud `a` y
/// ruido unitario: (dado 1, dado 0).
fn veros(z: f64, p: f64, c: usize, a: f64) -> (f64, f64) {
    let g = |m: f64| (-(z - a * m).powi(2) / 2.0).exp();
    let bin: &[f64] = match c {
        1 => &[1.0],
        2 => &[1.0 - p, p],
        _ => &[(1.0 - p) * (1.0 - p), 2.0 * p * (1.0 - p), p * p],
    };
    let (mut u, mut n) = (1e-30, 1e-30);
    for (k, b) in bin.iter().enumerate() {
        let m = |x: usize| (2.0 * (k + x) as f64 - c as f64) / c as f64;
        u += b * g(m(1));
        n += b * g(m(0));
    }
    (u, n)
}

struct Salida {
    /// Por método: puntaje de cada comprador, en sigmas o su equivalente sqrt(2 ln).
    v: [Vec<f64>; 4],
}

fn puntuar(z: &[f64], p: &[f64], x: &[Vec<bool>]) -> Salida {
    let l = z.len();
    let u = |p: f64, b: bool| {
        if b {
            ((1.0 - p) / p).sqrt()
        } else {
            -(p / (1.0 - p)).sqrt()
        }
    };
    let lineal = |w: &[f64], sub: bool| -> Vec<f64> {
        // Cota de Kearns-Saul de la varianza subgaussiana de cada posición.
        let prox = |p: f64| {
            if !sub || (p - 0.5).abs() < 1e-6 {
                1.0
            } else {
                (1.0 - 2.0 * p) / (2.0 * ((1.0 - p) / p).ln()) / (p * (1.0 - p))
            }
        };
        let n: f64 = (0..l).map(|i| w[i] * w[i] * prox(p[i])).sum::<f64>().sqrt();
        x.iter()
            .map(|x| (0..l).map(|i| w[i] * u(p[i], x[i])).sum::<f64>() / n)
            .collect()
    };
    // Sin la parte común a todos los compradores: a (2p - 1).
    let num: f64 = (0..l).map(|i| z[i] * (2.0 * p[i] - 1.0)).sum();
    let den: f64 = (0..l).map(|i| (2.0 * p[i] - 1.0).powi(2)).sum();
    let a = if den > 0.0 { num / den } else { 0.0 };
    // El peso óptimo a baja señal es proporcional a sqrt(p (1 - p)).
    let c: Vec<f64> = (0..l)
        .map(|i| (z[i] - a * (2.0 * p[i] - 1.0)) * 2.0 * (p[i] * (1.0 - p[i])).sqrt())
        .collect();
    // Cociente de verosimilitudes con el modelo más probable, elegido sin mirar a ningún comprador.
    let pot = z.iter().map(|z| z * z).sum::<f64>() / l as f64;
    let mut mejor = (f64::MIN, 1, 1.0, 1.0);
    for co in 1..=3 {
        let m2 = p
            .iter()
            .map(|p| (2.0 * p - 1.0).powi(2) + 4.0 * p * (1.0 - p) / co as f64)
            .sum::<f64>()
            / l as f64;
        for snr in [0.03, 0.06, 0.12, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 40.0] {
            // z = a m + ruido s, con a^2 m2 + s^2 = pot y a^2 m2 / s^2 = snr.
            let s = (pot / (1.0 + snr)).sqrt();
            let a = (snr / m2).sqrt();
            let v: f64 = (0..l)
                .map(|i| {
                    let (u, n) = veros(z[i] / s, p[i], co, a);
                    (p[i] * u + (1.0 - p[i]) * n).ln() - s.ln()
                })
                .sum();
            if v > mejor.0 {
                mejor = (v, co, s, a);
            }
        }
    }
    let (_, co, s, a) = mejor;
    let tab: Vec<(f64, f64)> = (0..l)
        .map(|i| {
            let (u, n) = veros(z[i] / s, p[i], co, a);
            let f = p[i] * u + (1.0 - p[i]) * n;
            ((u / f).ln(), (n / f).ln())
        })
        .collect();
    let llr = x
        .iter()
        .map(|x| {
            let s: f64 = (0..l).map(|i| if x[i] { tab[i].0 } else { tab[i].1 }).sum();
            (2.0 * s.max(0.0)).sqrt()
        })
        .collect();
    Salida {
        v: [lineal(z, false), lineal(z, true), lineal(&c, true), llr],
    }
}

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    let hilos = std::thread::available_parallelism().map_or(1, |v| v.get());
    // Umbral con las hipótesis del modo ciego (640 geometrías).
    let t = umbral(640.0);
    println!("{n} pruebas por celda, umbral {t:.2}. Aciertos % / coludidos por prueba / falsas; mediana del mejor coludido.");
    println!("lineal = simétrico de libro; cota = el mismo con cota rigurosa; centrado = sin la parte común; veros = cociente de verosimilitudes");
    let repartos = [
        Reparto::Medio,
        Reparto::Arcoseno(0.01),
        Reparto::Arcoseno(0.1),
        Reparto::Arcoseno(0.2),
        Reparto::Arcoseno(0.3),
    ];
    let mezclas = [
        ("unica", Mezcla::Pesos(&[1.0])),
        ("prom 2", Mezcla::Pesos(&[0.5, 0.5])),
        ("prom 3", Mezcla::Pesos(&[1.0 / 3.0; 3])),
        ("pond 3", Mezcla::Pesos(&[0.6, 0.3, 0.1])),
        ("reg 2", Mezcla::Regiones(2)),
        ("reg 3", Mezcla::Regiones(3)),
        ("minoria 3", Mezcla::Minoria(3)),
        ("maximo 3", Mezcla::Maximo(3)),
    ];
    for largo in [400usize, 512, 600, 800] {
        // Señal por posición de una copia única: energía total fija, la que se midió en H2 con 512.
        for (nr, rho) in [
            ("limpia 0,89", 0.893f64),
            ("escala+jpeg 0,67", 0.667),
            ("recorte 75 0,53", 0.53),
        ] {
            if largo != 600 && nr.starts_with("escala") {
                continue;
            }
            let snr = rho * rho / (1.0 - rho * rho) * 512.0 / largo as f64;
            for rep in repartos {
                if largo != 600 && !matches!(rep, Reparto::Arcoseno(x) if x == 0.2) {
                    continue;
                }
                for (nm, mez) in mezclas {
                    let sig = AtomicUsize::new(0);
                    let datos = Mutex::new(Vec::new());
                    std::thread::scope(|s| {
                        for _ in 0..hilos {
                            s.spawn(|| loop {
                                let i = sig.fetch_add(1, Ordering::Relaxed);
                                if i >= n {
                                    break;
                                }
                                let mut r = Rng::con_semilla(SEMILLA + i as u64);
                                let p: Vec<f64> = (0..largo)
                                    .map(|_| match rep {
                                        Reparto::Medio => 0.5,
                                        Reparto::Arcoseno(t) => {
                                            let a = t.sqrt().asin();
                                            let b = std::f64::consts::FRAC_PI_2 - a;
                                            (a + (b - a) * r.uniforme()).sin().powi(2)
                                        }
                                    })
                                    .collect();
                                let x: Vec<Vec<bool>> = (0..N)
                                    .map(|_| p.iter().map(|p| r.uniforme() < *p).collect())
                                    .collect();
                                let c = mez.copias();
                                let z: Vec<f64> = (0..largo)
                                    .map(|i| {
                                        let v: Vec<bool> = (0..c).map(|j| x[j][i]).collect();
                                        mez.valor(&v, &mut r) * snr.sqrt() + gauss(&mut r)
                                    })
                                    .collect();
                                let o = puntuar(&z, &p, &x);
                                let f = o.v.map(|v| {
                                    let cul = v[..c].iter().filter(|u| **u >= t).count();
                                    let ino = v[c..].iter().copied().fold(f64::MIN, f64::max);
                                    let max = v[..c].iter().copied().fold(f64::MIN, f64::max);
                                    (cul, ino, max)
                                });
                                datos.lock().unwrap().push(f);
                            });
                        }
                    });
                    let d = datos.into_inner().unwrap();
                    print!("L {largo} {nr:<17} {:<14} {nm:<10}", format!("{rep:?}"));
                    for m in 0..4 {
                        let ac = d.iter().filter(|f| f[m].0 > 0 && f[m].1 < t).count();
                        let id: usize = d.iter().map(|f| f[m].0).sum();
                        let fa = d.iter().filter(|f| f[m].1 >= t).count();
                        let mut q: Vec<f64> = d.iter().map(|f| f[m].2).collect();
                        q.sort_by(|a, b| a.total_cmp(b));
                        let ino = d.iter().map(|f| f[m].1).fold(f64::MIN, f64::max);
                        print!(
                            " | {:>5.1} {:.2} {fa} m{:.1} i{ino:.1}",
                            100.0 * ac as f64 / n as f64,
                            id as f64 / n as f64,
                            q[n / 2]
                        );
                    }
                    println!();
                }
            }
        }
    }
}
