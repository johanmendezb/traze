//! Prototipo de H5: al reducir y comprimir, ¿qué falla primero, la geometría o la carga?
//!
//! Para cada caso mide la carga con la geometría verdadera (`forzada`), si alguna geometría finalista de la
//! ventana central cae a menos de un píxel del original de la verdadera, y la detección completa.
//! Solo semillas de calibración. Uso: `-- [pruebas] [lado]`.

use traze_attacks::{aplicar_con_verdad, Ataque};
use traze_core::{
    afin::Afin,
    capas,
    ciego::{self, Estimador, Parametros},
    color, imagen,
    plantilla::Plantilla,
    rng::Rng,
    IdContenido, LlaveCliente, VersionAlgoritmo,
};
use traze_synth::Escena;

fn llave(r: &mut Rng) -> LlaveCliente {
    let mut b = [0u8; 32];
    b.iter_mut().for_each(|v| *v = r.siguiente() as u8);
    LlaveCliente::desde_bytes(b)
}

/// Error máximo entre dos geometrías en las esquinas de la copia, en píxeles del original y módulo la
/// tesela.
fn error(a: &Afin, b: &Afin, w: f64, h: f64) -> f64 {
    let (Some(ia), Some(ib)) = (a.inversa(), b.inversa()) else {
        return f64::INFINITY;
    };
    let c = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].map(|(x, y)| {
        let (p, q) = (ia.aplicar(x, y), ib.aplicar(x, y));
        (p.0 - q.0, p.1 - q.1)
    });
    let k = (
        (c[0].0 / 64.0).round() * 64.0,
        (c[0].1 / 64.0).round() * 64.0,
    );
    c.iter()
        .map(|d| ((d.0 - k.0).powi(2) + (d.1 - k.1).powi(2)).sqrt())
        .fold(0.0, f64::max)
}

fn main() {
    let v: Vec<usize> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let n = v.first().copied().unwrap_or(30);
    let lado = v.get(1).copied().unwrap_or(256) as u32;
    println!("| Caso | Escena | Carga con geometría conocida, σ (mín) | Geometría hallada | Detecta |\n|---|---|---|---|---|");
    for (f, q) in [
        (1.0, 50),
        (0.75, 75),
        (0.75, 50),
        (0.5, 95),
        (0.5, 85),
        (0.5, 75),
        (0.5, 50),
    ] {
        let mut total = [0usize; 3];
        for (ie, e) in Escena::TODAS.iter().enumerate() {
            let r: Vec<(f64, bool, bool)> = std::thread::scope(|s| {
                let hilos = 12;
                let m: Vec<_> = (0..hilos)
                    .map(|t| {
                        s.spawn(move || {
                            (0..n)
                                .filter(|i| i % hilos == t)
                                .map(|i| {
                                    let mut r = Rng::con_semilla(
                                        0xCA11_B000_0500_0000 + (ie * 100_000 + i) as u64,
                                    );
                                    let o = traze_synth::imagen(*e, lado, lado, &mut r);
                                    let k = llave(&mut r);
                                    let c = IdContenido::de_bytes(o.as_raw());
                                    let id = (r.siguiente() % 1000) as u16;
                                    let m = capas::marcar_rgb(&o, id, &k, &c);
                                    let a = Ataque::Cadena(vec![
                                        Ataque::Escala { factor: f },
                                        Ataque::Jpeg { calidad: q },
                                    ]);
                                    let (m, g) = aplicar_con_verdad(&m, &a, &mut r);
                                    let g = g.afin_en(0.0, 0.0);
                                    let d =
                                        imagen::detectar_ciego_forzado(&m, &[c], &k, &[g.into()]);
                                    let carga = d.puntajes.get(id as usize).copied().unwrap_or(0.0);
                                    let est = Estimador::nuevo(
                                        &Plantilla::de_llave(&k, VersionAlgoritmo::ACTUAL),
                                        Parametros::default(),
                                    );
                                    let y = color::luminancia(&m);
                                    let w = y.ancho.min(340);
                                    let (x0, y0) = ((y.ancho - w) / 2, (y.alto - w) / 2);
                                    let b = ciego::blanquear(&y.recorte(x0, y0, w, w));
                                    let g = Afin {
                                        t: [g.t[0] - x0 as f64, g.t[1] - y0 as f64],
                                        ..g
                                    };
                                    let bien = est.estimar(&b, true).iter().any(|c| {
                                        error(&c.geo.afin_en(127.0, 127.0), &g, w as f64, w as f64)
                                            < 1.0
                                    });
                                    let d = imagen::detectar_ciego_rgb(&m, &[c], &[k]);
                                    let si = d
                                        .acusados
                                        .first()
                                        .is_some_and(|a| a.token.0 == id.to_string());
                                    (carga, bien, si)
                                })
                                .collect::<Vec<_>>()
                        })
                    })
                    .collect();
                m.into_iter().flat_map(|h| h.join().unwrap()).collect()
            });
            let mut u: Vec<f64> = r.iter().map(|x| x.0).collect();
            u.sort_by(f64::total_cmp);
            let g = r.iter().filter(|x| x.1).count();
            let d = r.iter().filter(|x| x.2).count();
            let t = imagen::umbral_ciego(1, 1);
            total[0] += u.iter().filter(|u| **u >= t).count();
            total[1] += g;
            total[2] += d;
            println!(
                "| {f}× JPEG {q} | {} | {:.1} ({:.1}) | {g}/{n} | {d}/{n} |",
                e.nombre(),
                u[n / 2],
                u[0]
            );
        }
        println!(
            "| {f}× JPEG {q} | **total** | {} sobre el umbral | {} | {} de {} |",
            total[0],
            total[1],
            total[2],
            6 * n
        );
    }
}
