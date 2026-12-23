//! Prototipo de E8 para H2: detección ciega completa, por fila y por escena, con semillas de
//! calibración.
//!
//! `cargo run --release -p traze-bench --example prototipo_ciego -- [pruebas] [lado]`

#![allow(clippy::type_complexity)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use traze_attacks::{aplicar_imagen, Ataque};
use traze_core::{capas, imagen, rng::Rng, IdContenido, LlaveCliente};
use traze_synth::Escena;

const SEMILLA: u64 = 0xCA11_B000_0000_E8E9;

fn main() {
    let arg = |i: usize, d: u32| {
        std::env::args()
            .nth(i)
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let (n, lado) = (arg(1, 300) as usize, arg(2, 256));
    let rec = |f| Ataque::Recorte { fraccion: f };
    let esc = |f| Ataque::Escala { factor: f };
    let rot = |g| Ataque::Rotacion { grados: g };
    let q = |c| Ataque::Jpeg { calidad: c };
    let par = |a, b| Ataque::Cadena(vec![a, b]);
    let filas = [
        ("ninguno", Ataque::Ninguno),
        ("jpeg 75", q(75)),
        ("jpeg 50", q(50)),
        ("recorte 25 jpeg 75", par(rec(0.25), q(75))),
        ("recorte 50", rec(0.5)),
        ("esquina 50", Ataque::RecorteEsquina { fraccion: 0.5 }),
        ("recorte 75", rec(0.75)),
        ("escala 0,5", esc(0.5)),
        ("escala 0,75", esc(0.75)),
        ("escala 2", esc(2.0)),
        ("recorte 25 escala 0,75", par(rec(0.25), esc(0.75))),
        ("escala 0,75 jpeg 75", par(esc(0.75), q(75))),
        (
            "anisotropa",
            Ataque::EscalaAnisotropa {
                horizontal: 1.0,
                vertical: 0.9,
            },
        ),
        ("rotacion 1", rot(1.0)),
        ("rotacion 5", rot(5.0)),
        ("rot 5 recorte 25", par(rot(5.0), rec(0.25))),
        ("rot 3 escala 0,75", par(rot(3.0), esc(0.75))),
        ("volteo", Ataque::Volteo),
        // Fuera de la tabla de H2: dónde se rompe.
        ("limite rot 5 jpeg 75", par(rot(5.0), q(75))),
        ("limite esc 0,5 jpeg 75", par(esc(0.5), q(75))),
        ("limite esc 0,75 jpeg 50", par(esc(0.75), q(50))),
        ("limite recorte 75 jpeg 75", par(rec(0.75), q(75))),
        ("limite recorte 85", rec(0.85)),
        ("limite rot 20", rot(20.0)),
        ("limite escala 0,4", esc(0.4)),
        ("limite escala 0,3", esc(0.3)),
        ("limite escala 3", esc(3.0)),
    ];
    let hilos = std::thread::available_parallelism().map_or(1, |v| v.get());
    let solo = std::env::var("SOLO").unwrap_or_default();
    println!("{n} pruebas por fila, {lado}x{lado}");
    println!("fila                    aciertos  falsas  fallos por escena (deg 1f fig tex pla mez)  puntaje p1/p5/p50  ms");
    for (nombre, ataque) in filas.iter().filter(|f| f.0.contains(&solo)) {
        let sig = AtomicUsize::new(0);
        let datos: Mutex<Vec<(usize, bool, bool, f64, f64)>> = Mutex::new(Vec::new());
        std::thread::scope(|s| {
            for _ in 0..hilos {
                s.spawn(|| loop {
                    let i = sig.fetch_add(1, Ordering::Relaxed);
                    if i >= n {
                        break;
                    }
                    let mut r = Rng::con_semilla(SEMILLA + i as u64);
                    let ie = i % 6;
                    let o = traze_synth::imagen(Escena::TODAS[ie], lado, lado, &mut r);
                    let mut b = [0u8; 32];
                    b.iter_mut().for_each(|v| *v = r.siguiente() as u8);
                    let llave = LlaveCliente::desde_bytes(b);
                    let id = (r.siguiente() % 1000) as u16;
                    let cont = IdContenido::de_bytes(o.as_raw());
                    let c =
                        aplicar_imagen(&capas::marcar_rgb(&o, id, &llave, &cont), ataque, &mut r);
                    let t = std::time::Instant::now();
                    let d = imagen::detectar_ciego_rgb(&c, &[cont], &[llave]);
                    let ms = t.elapsed().as_secs_f64() * 1e3;
                    let bien = d
                        .acusados
                        .first()
                        .is_some_and(|a| a.token.0 == id.to_string());
                    let mal = d.acusados.iter().any(|a| a.token.0 != id.to_string());
                    datos
                        .lock()
                        .unwrap()
                        .push((ie, bien, mal, d.puntaje_maximo, ms));
                });
            }
        });
        let d = datos.into_inner().unwrap();
        let mut f = [0usize; 6];
        d.iter().filter(|x| !x.1).for_each(|x| f[x.0] += 1);
        let ord = |k: fn(&(usize, bool, bool, f64, f64)) -> f64| {
            let mut v: Vec<f64> = d.iter().map(k).collect();
            v.sort_by(|a, b| a.total_cmp(b));
            v
        };
        let (z, t) = (ord(|x| x.3), ord(|x| x.4));
        println!(
            "{nombre:<24} {:>6.2}  {}  {f:?}  {:.1}/{:.1}/{:.1}  {:.0}",
            100.0 * d.iter().filter(|x| x.1).count() as f64 / n as f64,
            d.iter().filter(|x| x.2).count(),
            z[n / 100],
            z[n / 20],
            z[n / 2],
            t[n / 2]
        );
    }
}
