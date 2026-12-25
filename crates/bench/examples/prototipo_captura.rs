//! Prototipo de H5: ¿dónde deja de leerse la huella en la foto de una pantalla?
//!
//! Mueve un parámetro del simulador a la vez y cuenta detecciones a ciegas. Solo semillas de calibración. Uso: `-- [pruebas]`.

use traze_attacks::{aplicar_con_verdad, Ataque, Captura};
use traze_core::{capas, imagen, rng::Rng, IdContenido, LlaveCliente};
use traze_synth::Escena;

const LADOS: (u32, u32) = (1080, 1350);

fn probar(i: usize, ataque: &Ataque) -> (bool, f64) {
    let mut r = Rng::con_semilla(0xCA11_B000_0600_0000 + i as u64);
    let o = traze_synth::imagen(Escena::TODAS[i % 6], LADOS.0, LADOS.1, &mut r);
    let mut b = [0u8; 32];
    b.iter_mut().for_each(|v| *v = r.siguiente() as u8);
    let k = LlaveCliente::desde_bytes(b);
    let c = IdContenido::de_bytes(o.as_raw());
    let id = (r.siguiente() % 1000) as u16;
    let m = capas::marcar_rgb(&o, id, &k, &c);
    let (m, _) = aplicar_con_verdad(&m, ataque, &mut r);
    let d = imagen::detectar_ciego_rgb(&m, &[c], &[k]);
    let si = (d.acusados.first()).is_some_and(|a| a.token.0 == id.to_string());
    (si, d.puntaje_maximo - d.umbral)
}

fn main() {
    let n = (std::env::args().nth(1).and_then(|a| a.parse().ok())).unwrap_or(60);
    let base = Captura {
        inclinacion: 10.0,
        moire: true,
        desenfoque: 0.4,
        ruido: 1.0,
    };
    let mut casos: Vec<(String, Ataque)> = Vec::new();
    let mut f = |t: String, c: Captura| casos.push((t, Ataque::Captura(c)));
    for g in [0.0, 5.0, 15.0, 25.0, 35.0, 45.0] {
        let c = Captura {
            inclinacion: g,
            ..base.clone()
        };
        f(format!("inclinación {g}°"), c);
    }
    for s in [0.0, 1.2, 2.0, 2.5, 3.0, 4.0] {
        let c = Captura {
            desenfoque: s,
            ..base.clone()
        };
        f(format!("desenfoque {s} px"), c);
    }
    for v in [8.0, 32.0, 128.0, 512.0] {
        let c = Captura {
            ruido: v,
            ..base.clone()
        };
        f(format!("ruido {v}x"), c);
    }
    for (lado, calidad) in [(1600, 75), (1280, 75), (1280, 50), (960, 75), (800, 75)] {
        casos.push((
            format!("base y mensajería a {lado}, calidad {calidad}"),
            Ataque::Cadena(vec![
                Ataque::Captura(base.clone()),
                Ataque::Mensajeria { lado, calidad },
            ]),
        ));
    }
    println!("| Caso | Detecta | Margen mediano, σ | Margen mínimo, σ |\n|---|---|---|---|");
    for (t, a) in &casos {
        let hilos = std::thread::available_parallelism().map_or(4, |n| n.get());
        let mut v: Vec<(bool, f64)> = std::thread::scope(|s| {
            let m: Vec<_> = (0..hilos)
                .map(|h| {
                    s.spawn(move || {
                        (h..n)
                            .step_by(hilos)
                            .map(|i| probar(i, a))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            m.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        v.sort_by(|a, b| a.1.total_cmp(&b.1));
        let si = v.iter().filter(|x| x.0).count();
        println!("| {t} | {si}/{n} | {:.1} | {:.1} |", v[n / 2].1, v[0].1);
    }
}
