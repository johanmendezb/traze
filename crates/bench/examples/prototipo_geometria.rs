//! Prototipo de E8 para H2: ¿con qué frecuencia y con qué error se recupera la geometría sin el
//! original? Mide la búsqueda sola, sin decodificar. Siempre con semillas de calibración.
//!
//! `cargo run --release -p traze-bench --example prototipo_geometria -- [pruebas] [lado] [ángulos] [paso en milésimas]`

#![allow(clippy::type_complexity)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use traze_attacks::{aplicar_con_verdad, Ataque};
use traze_core::{
    afin::Afin,
    capas,
    ciego::{Candidata, Estimador, Parametros},
    color,
    plantilla::Plantilla,
    rng::Rng,
    IdContenido, LlaveCliente,
};
use traze_synth::Escena;

const SEMILLA: u64 = 0xCA11_B000_0000_E8E8;

fn main() {
    let arg = |i: usize, d: u32| {
        std::env::args()
            .nth(i)
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let (n, lado) = (arg(1, 300) as usize, arg(2, 256));
    let (angulos, paso_ln) = (arg(3, 360) as usize, arg(4, 10) as f64 / 1000.0);
    let rec = |f| Ataque::Recorte { fraccion: f };
    let esc = |f| Ataque::Escala { factor: f };
    let rot = |g| Ataque::Rotacion { grados: g };
    let q = |c| Ataque::Jpeg { calidad: c };
    let par = |a, b| Ataque::Cadena(vec![a, b]);
    let filas = [
        ("ninguno", Ataque::Ninguno),
        ("jpeg 50", q(50)),
        ("recorte 25 jpeg 75", par(rec(0.25), q(75))),
        ("recorte 75", rec(0.75)),
        ("escala 0,5", esc(0.5)),
        ("escala 0,75", esc(0.75)),
        ("escala 2", esc(2.0)),
        ("escala 0,75 jpeg 75", par(esc(0.75), q(75))),
        (
            "anisotropa",
            Ataque::EscalaAnisotropa {
                horizontal: 1.0,
                vertical: 0.9,
            },
        ),
        ("rotacion 5", rot(5.0)),
        ("rot 5 recorte 25", par(rot(5.0), rec(0.25))),
        ("rot 3 escala 0,75", par(rot(3.0), esc(0.75))),
        ("volteo", Ataque::Volteo),
    ];
    let hilos = std::thread::available_parallelism().map_or(1, |v| v.get());
    println!("{n} pruebas por fila, {lado}x{lado}");
    println!("fila                   bien %   fallos por escena (deg 1f fig tex pla mez)   p99 escala %  p99 rot  fase p1/p50 (mal max)  ms");
    let solo = std::env::var("SOLO").unwrap_or_default();
    for (nombre, ataque) in filas.iter().filter(|f| f.0.contains(&solo)) {
        let sig = AtomicUsize::new(0);
        let datos: Mutex<Vec<(usize, bool, f64, f64, f64, f64)>> = Mutex::new(Vec::new());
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
                    let m = capas::marcar_rgb(&o, id, &llave, &IdContenido::de_bytes(o.as_raw()));
                    let (c, verdad) = aplicar_con_verdad(&m, ataque, &mut r);
                    let verdad = verdad.afin_en(0.0, 0.0);
                    let y = color::luminancia(&c);
                    let mut parametros = Parametros::default();
                    parametros.angulos = angulos;
                    parametros.paso_ln = paso_ln;
                    let est = Estimador::nuevo(
                        &Plantilla::de_llave(&llave, traze_core::VersionAlgoritmo::ACTUAL),
                        parametros,
                    );
                    let t = std::time::Instant::now();
                    let v = {
                        let mut v = est.estimar(&traze_core::ciego::blanquear(&y), true);
                        for mut c in est.estimar(
                            &traze_core::ciego::blanquear(&traze_core::ciego::reducir(&y)),
                            false,
                        ) {
                            let mut a = c.geo.afin_en(0.0, 0.0);
                            a.m.iter_mut().for_each(|m| *m *= 2.0);
                            a.t.iter_mut().for_each(|t| *t = 2.0 * *t + 0.5);
                            c.geo = a.into();
                            v.push(c);
                        }
                        v.sort_by(|a, b| b.fase.total_cmp(&a.fase));
                        v
                    };
                    let ms = t.elapsed().as_secs_f64() * 1e3;
                    let g: Candidata = v[0];
                    let d = verdad.inversa().unwrap().tras(&g.geo.afin_en(0.0, 0.0));
                    // Bien si, descontando teselas enteras, ningún punto del centro se corre 1,5 px.
                    let (cx, cy) = (c.width() as f64 / 2.0, c.height() as f64 / 2.0);
                    let (ox, oy) = g
                        .geo
                        .afin_en(0.0, 0.0)
                        .inversa()
                        .unwrap_or(Afin::IDENTIDAD)
                        .aplicar(cx, cy);
                    let mut peor = 0f64;
                    let (px, py) = d.aplicar(ox, oy);
                    let base = (
                        ((px - ox) / 64.0).round() * 64.0,
                        ((py - oy) / 64.0).round() * 64.0,
                    );
                    for (ex, ey) in [(-60.0, -60.0), (60.0, -60.0), (-60.0, 60.0), (60.0, 60.0)] {
                        let (qx, qy) = d.aplicar(ox + ex, oy + ey);
                        peor = peor.max((qx - ox - ex - base.0).hypot(qy - oy - ey - base.1));
                    }
                    let es =
                        100.0 * (g.geo.afin_en(0.0, 0.0).escala() / verdad.escala() - 1.0).abs();
                    let ro = (g.geo.afin_en(0.0, 0.0).rotacion() - verdad.rotacion()).abs();
                    datos
                        .lock()
                        .unwrap()
                        .push((ie, peor < 1.5, es, ro, g.fase, ms));
                });
            }
        });
        let d = datos.into_inner().unwrap();
        let bien = d.iter().filter(|x| x.1).count();
        let mut f = [0usize; 6];
        d.iter().filter(|x| !x.1).for_each(|x| f[x.0] += 1);
        let ord = |mut v: Vec<f64>| {
            v.sort_by(|a, b| a.total_cmp(b));
            v
        };
        let (e, r) = (
            ord(d.iter().map(|x| x.2).collect()),
            ord(d.iter().map(|x| x.3).collect()),
        );
        let z = ord(d.iter().filter(|x| x.1).map(|x| x.4).collect());
        let zm = d.iter().filter(|x| !x.1).map(|x| x.4).fold(0.0, f64::max);
        let t = ord(d.iter().map(|x| x.5).collect());
        let p = |v: &[f64], q: f64| {
            v.get((v.len() as f64 * q) as usize)
                .copied()
                .unwrap_or(f64::NAN)
        };
        println!(
            "{nombre:<22} {:>6.2}   {f:?}   {:.2}  {:.3}   {:.1}/{:.1} ({zm:.1})   {:.1}",
            100.0 * bien as f64 / n as f64,
            p(&e, 0.99),
            p(&r, 0.99),
            p(&z, 0.01),
            p(&z, 0.5),
            p(&t, 0.5),
        );
    }
}
