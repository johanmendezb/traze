//! Prototipo de E8 para H3: hasta dónde llega el código de Tardos fuera de la tabla, y qué pasa al mezclar
//! copias del formato anterior. Solo usa semillas de calibración.
//!
//! `cargo run --release -p traze-bench --example prototipo_mezclas -- [pruebas] [lado]`

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use traze_attacks::{aplicar_imagen, mezclar, Ataque, Mezcla};
use traze_core::{capas, imagen, rng::Rng, IdContenido, LlaveCliente, VersionAlgoritmo as V};
use traze_synth::Escena;

const SEMILLA: u64 = 0xCA11_B000_0000_E811;

fn main() {
    let arg = |i: usize, d: usize| {
        let v = std::env::args().nth(i).and_then(|v| v.parse().ok());
        v.unwrap_or(d)
    };
    let (n, lado) = (arg(1, 300), arg(2, 256) as u32);
    let (prom, reg) = (Mezcla::Promedio, Mezcla::Regiones);
    let q75 = Ataque::Jpeg { calidad: 75 };
    let q50 = Ataque::Jpeg { calidad: 50 };
    let nada = Ataque::Ninguno;
    let rec = |f| Ataque::Recorte { fraccion: f };
    let esc = Ataque::Escala { factor: 0.75 };
    let par = |a: &Ataque, b: &Ataque| Ataque::Cadena(vec![a.clone(), b.clone()]);
    let filas = [
        (V::V3, 3, &reg, q75.clone()),
        (V::V3, 3, &prom, q50),
        (V::V3, 3, &prom, esc.clone()),
        (V::V3, 3, &reg, esc.clone()),
        (V::V3, 2, &prom, par(&esc, &q75)),
        (V::V3, 3, &prom, par(&esc, &q75)),
        (V::V3, 2, &prom, rec(0.5)),
        (V::V3, 3, &prom, rec(0.5)),
        (V::V3, 2, &reg, rec(0.5)),
        (V::V3, 3, &reg, rec(0.5)),
        (V::V3, 2, &prom, rec(0.75)),
        (V::V3, 3, &prom, rec(0.75)),
        (V::V3, 4, &prom, nada.clone()),
        (V::V3, 5, &prom, nada.clone()),
        (V::V3, 8, &prom, nada.clone()),
        (V::V3, 4, &reg, nada.clone()),
        (V::V3, 5, &reg, nada.clone()),
        (V::V3, 8, &reg, nada.clone()),
        // El código corrector no se diseñó para mezclas.
        (V::V2, 2, &prom, nada.clone()),
        (V::V2, 3, &prom, nada.clone()),
        (V::V2, 3, &prom, q75.clone()),
        (V::V2, 2, &reg, nada.clone()),
        (V::V2, 3, &reg, nada),
    ];
    let hilos = std::thread::available_parallelism().map_or(1, |v| v.get());
    println!("{n} pruebas por fila, {lado}x{lado}. Por modo: aciertos %, identificados por prueba, pruebas con un inocente acusado, inocente más alto");
    for (v, k, mezcla, ataque) in &filas {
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
                    let o = traze_synth::imagen(Escena::TODAS[i % 6], lado, lado, &mut r);
                    let mut b = [0u8; 32];
                    b.iter_mut().for_each(|v| *v = r.siguiente() as u8);
                    let llave = LlaveCliente::desde_bytes(b);
                    let c = IdContenido::de_bytes(o.as_raw());
                    let mut ids: Vec<u16> = Vec::new();
                    while ids.len() < *k {
                        let j = (r.siguiente() % 1000) as u16;
                        if !ids.contains(&j) {
                            ids.push(j);
                        }
                    }
                    let copias: Vec<_> = (ids.iter())
                        .map(|j| capas::marcar_con_version(&o, *j, &llave, &c, *v))
                        .collect();
                    let m = aplicar_imagen(&mezclar(&copias, mezcla, &mut r), ataque, &mut r);
                    let k = [llave];
                    let d = [
                        imagen::detectar_ciego_rgb(&m, &[c], &k),
                        imagen::detectar_informado_rgb(&m, &o, &c, &k),
                    ]
                    .map(|d| {
                        let real = |t: &str| t.parse().is_ok_and(|j: u16| ids.contains(&j));
                        let bien = d.acusados.iter().filter(|a| real(&a.token.0)).count();
                        let inocente = (d.puntajes.iter().enumerate())
                            .filter(|(j, _)| !ids.contains(&(*j as u16)))
                            .fold(0f64, |m, (_, u)| m.max(*u));
                        (bien, d.acusados.len() > bien, inocente)
                    });
                    datos.lock().unwrap().push(d);
                });
            }
        });
        let d = datos.into_inner().unwrap();
        print!(
            "v{} {k} {:<9} {:<62}",
            v.numero(),
            format!("{mezcla:?}"),
            ataque.nombre()
        );
        for m in 0..2 {
            let nn = n as f64;
            print!(
                " | {:>6.2} {:.2} {:>3} {:.1}",
                100.0 * d.iter().filter(|d| d[m].0 > 0 && !d[m].1).count() as f64 / nn,
                d.iter().map(|d| d[m].0).sum::<usize>() as f64 / nn,
                d.iter().filter(|d| d[m].1).count(),
                d.iter().map(|d| d[m].2).fold(0.0, f64::max)
            );
        }
        println!();
    }
}
