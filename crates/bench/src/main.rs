//! Benchmark de Traze. Corre con un solo comando y semilla fija; con `--exigir-metas` sale con
//! código 1 si alguna fila queda bajo su meta (así falla la CI). Formato en docs/BENCHMARK.md.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use clap::Parser;
use traze_attacks::{aplicar_imagen, Ataque};
use traze_core::{capas, color, imagen, metricas, rng::Rng, LlaveCliente, TokenComprador};
use traze_synth::Escena;

/// Semilla base publicada. La medición usa semillas derivadas de esta, nunca las de calibración.
pub const SEMILLA_BASE: u64 = 20_261_213;
/// Semillas de calibración: rango separado del de medición (DEC-009). H1 no calibra: el umbral
/// sale de la teoría del código (5,5 sigma) y se mide aquí.
#[allow(dead_code)]
pub const SEMILLA_CALIBRACION: u64 = 0xCA11_B000_0000_0000;

const VERSION: &str = "h1";
const LADO: u32 = 256;
const COMPRADORES: u64 = 1000;
const META_ACIERTOS: f64 = 0.95;
const META_FALSAS: f64 = 0.001;

#[derive(Parser)]
#[command(name = "traze-bench", about = "Tabla de benchmark de Traze")]
struct Args {
    #[arg(long, default_value_t = SEMILLA_BASE)]
    semilla: u64,
    /// 1.000 pruebas por fila en lugar de 10.000.
    #[arg(long)]
    rapido: bool,
    /// Sale con código 1 si alguna fila o la invisibilidad queda bajo su meta.
    #[arg(long)]
    exigir_metas: bool,
    /// Solo las filas cuyo identificador empieza así (ninguno, recorte, escala, jpeg, limpio).
    #[arg(long)]
    solo: Option<String>,
    /// Imprime los fallos de cada fila por escena.
    #[arg(long)]
    detalle: bool,
    /// Número de hilos (por defecto, todos los núcleos).
    #[arg(long)]
    hilos: Option<usize>,
}

struct Fila {
    id: String,
    ataque: &'static str,
    parametro: String,
    /// `None`: archivo limpio sin marca, con un ataque al azar de las demás filas.
    que: Option<Ataque>,
}

fn filas() -> Vec<Fila> {
    let mut v = vec![Fila {
        id: "ninguno".into(),
        ataque: "Sin ataque",
        parametro: "-".into(),
        que: Some(Ataque::Ninguno),
    }];
    for p in [10, 25, 50] {
        v.push(Fila {
            id: format!("recorte-{p}"),
            ataque: "Recorte",
            parametro: format!("{p} %"),
            que: Some(Ataque::Recorte {
                fraccion: p as f32 / 100.0,
            }),
        });
    }
    for (f, t) in [
        (0.5f32, "0,5×"),
        (0.75, "0,75×"),
        (1.5, "1,5×"),
        (2.0, "2×"),
    ] {
        v.push(Fila {
            id: format!("escala-{f}"),
            ataque: "Escala",
            parametro: t.into(),
            que: Some(Ataque::Escala { factor: f }),
        });
    }
    for q in [95u8, 75, 50] {
        v.push(Fila {
            id: format!("jpeg-{q}"),
            ataque: "JPEG",
            parametro: format!("calidad {q}"),
            que: Some(Ataque::Jpeg { calidad: q }),
        });
    }
    v.push(Fila {
        id: "limpio".into(),
        ataque: "Archivo limpio",
        parametro: "sin marca".into(),
        que: None,
    });
    v
}

fn mezclar(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Semilla de una prueba: depende de (semilla base, fila, índice), no del orden de las filas.
fn semilla_prueba(base: u64, id: &str, indice: u64) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in id.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    mezclar(mezclar(base ^ h) ^ indice)
}

/// Llave de prueba derivada de la semilla en código (nunca escrita en archivos).
fn llave_prueba(rng: &mut Rng) -> LlaveCliente {
    let mut b = [0u8; 32];
    for c in b.chunks_exact_mut(8) {
        c.copy_from_slice(&rng.siguiente().to_le_bytes());
    }
    LlaveCliente::desde_bytes(b)
}

#[derive(Clone, Copy, Default)]
struct Prueba {
    escena: usize,
    acierto: bool,
    falsa: bool,
    margen: f64,
}

fn una_prueba(fila: &Fila, base: u64, indice: u64, ataques: &[Ataque]) -> Prueba {
    let mut rng = Rng::con_semilla(semilla_prueba(base, &fila.id, indice));
    let ie = (rng.siguiente() % 6) as usize;
    let escena = Escena::TODAS[ie];
    let original = traze_synth::imagen(escena, LADO, LADO, &mut rng);
    let llave = llave_prueba(&mut rng);
    let comprador = rng.siguiente() % COMPRADORES;
    let (copia, ataque) = match &fila.que {
        Some(a) => (
            capas::marcar_rgb(&original, comprador as u16, &llave),
            a.clone(),
        ),
        None => {
            let a = ataques[(rng.siguiente() % ataques.len() as u64) as usize].clone();
            (original.clone(), a)
        }
    };
    let sospechosa = aplicar_imagen(&copia, &ataque, &mut rng);
    let d = imagen::detectar_informado_rgb(&sospechosa, &original, &llave);
    let verdad = TokenComprador(comprador.to_string());
    let acierto = fila.que.is_some() && d.acusados.first().map(|a| &a.token) == Some(&verdad);
    let falsa = d
        .acusados
        .iter()
        .any(|a| fila.que.is_none() || a.token != verdad);
    Prueba {
        escena: ie,
        acierto,
        falsa,
        margen: d.margen_sigma,
    }
}

fn en_paralelo<T: Send + Default + Clone>(
    n: usize,
    hilos: usize,
    f: impl Fn(usize) -> T + Sync,
) -> Vec<T> {
    let siguiente = AtomicUsize::new(0);
    let mut out = vec![T::default(); n];
    let partes: Vec<Vec<(usize, T)>> = std::thread::scope(|s| {
        let manijas: Vec<_> = (0..hilos)
            .map(|_| {
                s.spawn(|| {
                    let mut v = Vec::new();
                    loop {
                        let i = siguiente.fetch_add(1, Ordering::Relaxed);
                        if i >= n {
                            break;
                        }
                        v.push((i, f(i)));
                    }
                    v
                })
            })
            .collect();
        manijas.into_iter().map(|m| m.join().unwrap()).collect()
    });
    for p in partes {
        for (i, t) in p {
            out[i] = t;
        }
    }
    out
}

/// Límites del intervalo de Wilson al 95 %.
fn wilson(exitos: usize, n: usize) -> (f64, f64) {
    if n == 0 {
        return (0.0, 0.0);
    }
    let z = 1.959_964f64;
    let p = exitos as f64 / n as f64;
    let nn = n as f64;
    let den = 1.0 + z * z / nn;
    let centro = (p + z * z / (2.0 * nn)) / den;
    let ancho = z * (p * (1.0 - p) / nn + z * z / (4.0 * nn * nn)).sqrt() / den;
    ((centro - ancho).max(0.0), (centro + ancho).min(1.0))
}

fn mediana(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

struct Resultado {
    fila_id: String,
    ataque: &'static str,
    parametro: String,
    limpio: bool,
    pruebas: usize,
    aciertos: usize,
    falsas: usize,
    margen: f64,
    ic: (f64, f64),
    cumple: bool,
    segundos: f64,
}

fn coma(v: f64, dec: usize) -> String {
    format!("{v:.dec$}").replace('.', ",")
}

fn main() {
    let a = Args::parse();
    let n = if a.rapido { 1_000 } else { 10_000 };
    let hilos = a
        .hilos
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |v| v.get()));
    let todas = filas();
    let ataques: Vec<Ataque> = todas.iter().filter_map(|f| f.que.clone()).collect();
    let elegidas: Vec<&Fila> = todas
        .iter()
        .filter(|f| {
            a.solo
                .as_ref()
                .map_or(true, |s| f.id.starts_with(s.as_str()))
        })
        .collect();
    eprintln!(
        "traze-bench {VERSION}: semilla {}, {n} pruebas por fila, {} filas, {hilos} hilos",
        a.semilla,
        elegidas.len()
    );

    let mut resultados = Vec::new();
    for f in &elegidas {
        let t0 = Instant::now();
        let pruebas = en_paralelo(n, hilos, |i| una_prueba(f, a.semilla, i as u64, &ataques));
        let aciertos = pruebas.iter().filter(|p| p.acierto).count();
        let falsas = pruebas.iter().filter(|p| p.falsa).count();
        let mut m: Vec<f64> = pruebas.iter().map(|p| p.margen).collect();
        let margen = mediana(&mut m);
        let limpio = f.que.is_none();
        let ic = wilson(aciertos, n);
        let tasa_falsas = falsas as f64 / n as f64;
        let cumple = tasa_falsas <= META_FALSAS && (limpio || ic.0 >= META_ACIERTOS);
        let r = Resultado {
            fila_id: f.id.clone(),
            ataque: f.ataque,
            parametro: f.parametro.clone(),
            limpio,
            pruebas: n,
            aciertos,
            falsas,
            margen,
            ic,
            cumple,
            segundos: t0.elapsed().as_secs_f64(),
        };
        eprintln!(
            "  {:<12} aciertos {:>6.2} %  falsas {:>5.2} %  margen {:>6.1}  {}  ({:.0} s)",
            r.fila_id,
            100.0 * aciertos as f64 / n as f64,
            100.0 * tasa_falsas,
            margen,
            if cumple { "cumple" } else { "NO CUMPLE" },
            r.segundos
        );
        if a.detalle {
            for (ei, e) in Escena::TODAS.iter().enumerate() {
                let de: Vec<&Prueba> = pruebas.iter().filter(|p| p.escena == ei).collect();
                let fallos = de.iter().filter(|p| !p.acierto && !limpio).count();
                let fa = de.iter().filter(|p| p.falsa).count();
                eprintln!(
                    "      {:<10} pruebas {:>5}  fallos {:>5}  falsas {:>3}",
                    e.nombre(),
                    de.len(),
                    fallos,
                    fa
                );
            }
        }
        resultados.push(r);
    }

    // Invisibilidad por escena.
    let por_escena = if a.rapido { 20 } else { 100 };
    let mut inv = Vec::new();
    for (ei, e) in Escena::TODAS.iter().enumerate() {
        let v = en_paralelo(por_escena, hilos, |i| {
            let mut rng = Rng::con_semilla(semilla_prueba(
                a.semilla,
                "invisibilidad",
                (ei * 100_000 + i) as u64,
            ));
            let o = traze_synth::imagen(*e, LADO, LADO, &mut rng);
            let llave = llave_prueba(&mut rng);
            let m = capas::marcar_rgb(&o, (rng.siguiente() % COMPRADORES) as u16, &llave);
            let (yo, ym) = (color::luminancia(&o), color::luminancia(&m));
            (metricas::psnr(&yo, &ym), metricas::ssim(&yo, &ym))
        });
        let psnr = v.iter().map(|x| x.0.min(99.0)).sum::<f64>() / v.len() as f64;
        let ssim = v.iter().map(|x| x.1).sum::<f64>() / v.len() as f64;
        let peor = v.iter().map(|x| x.0).fold(f64::INFINITY, f64::min);
        let peor_ssim = v.iter().map(|x| x.1).fold(f64::INFINITY, f64::min);
        inv.push((e.nombre(), psnr, ssim, peor, peor_ssim));
    }
    let psnr_medio = inv.iter().map(|x| x.1).sum::<f64>() / inv.len() as f64;
    let ssim_medio = inv.iter().map(|x| x.2).sum::<f64>() / inv.len() as f64;
    let peor = inv
        .iter()
        .min_by(|x, y| x.1.total_cmp(&y.1))
        .map(|x| (x.0, x.1))
        .unwrap();
    let peor_imagen = inv.iter().map(|x| x.3).fold(f64::INFINITY, f64::min);
    let inv_cumple = psnr_medio >= 40.0 && ssim_medio >= 0.98 && peor.1 >= 38.0;
    eprintln!(
        "  invisibilidad: PSNR medio {psnr_medio:.2} dB, SSIM medio {ssim_medio:.4}, peor escena {} {:.2} dB, peor imagen {peor_imagen:.2} dB",
        peor.0, peor.1
    );

    // Velocidad: 12 MP (4000 x 3000) en un núcleo, mediana de 5.
    let img12 = traze_synth::imagen(Escena::Mezcla, 4000, 3000, &mut Rng::con_semilla(a.semilla));
    let din = image::DynamicImage::ImageRgb8(img12);
    let llave = llave_prueba(&mut Rng::con_semilla(a.semilla ^ 0x5EED));
    let pedido = capas::PedidoMarca {
        token: TokenComprador("7".into()),
        texto_visible: None,
        con_metadatos: false,
    };
    let mut tiempos: Vec<f64> = (0..5)
        .map(|_| {
            let t = Instant::now();
            let m = capas::marcar_imagen(&din, &pedido, &llave).unwrap();
            std::hint::black_box(m);
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    let ms12 = mediana(&mut tiempos);
    eprintln!("  velocidad 12 MP: {ms12:.0} ms (mediana de 5, un hilo)");

    // Salidas.
    std::fs::create_dir_all("salidas").expect("crear salidas/");
    let mut csv = String::from("ataque,parametro,modo,pruebas,aciertos_pct,falsas_pct,margen_sigma_mediana,intervalo_95_aciertos,meta_aciertos,meta_falsas,cumple\n");
    for r in &resultados {
        let (acp, ic) = if r.limpio {
            ("".to_string(), "".to_string())
        } else {
            (
                format!("{:.2}", 100.0 * r.aciertos as f64 / r.pruebas as f64),
                format!("{:.2}-{:.2}", 100.0 * r.ic.0, 100.0 * r.ic.1),
            )
        };
        csv.push_str(&format!(
            "{},{},informado,{},{},{:.2},{:.2},{},{},{:.1},{}\n",
            r.ataque,
            r.parametro,
            r.pruebas,
            acp,
            100.0 * r.falsas as f64 / r.pruebas as f64,
            r.margen,
            ic,
            if r.limpio {
                "".into()
            } else {
                format!("{:.0}", 100.0 * META_ACIERTOS)
            },
            100.0 * META_FALSAS,
            if r.cumple { "si" } else { "no" }
        ));
    }
    let mut md = format!(
        "# Benchmark {VERSION}\n\nSemilla {}, {n} pruebas por fila{}, imágenes de {LADO}x{LADO}, \
         {COMPRADORES} compradores, modo informado. Primera tabla: no hay versión anterior con qué comparar.\n\n\
         | Ataque | Parámetro | Informado: aciertos | Informado: falsas | Informado: margen | Ciego | IC 95 % aciertos | Cumple |\n\
         |---|---|---|---|---|---|---|---|\n",
        a.semilla,
        if a.rapido { " (rápida)" } else { "" }
    );
    for r in &resultados {
        let (ac, mg, ic) = if r.limpio {
            ("-".to_string(), "-".to_string(), "-".to_string())
        } else {
            (
                format!(
                    "{} %",
                    coma(100.0 * r.aciertos as f64 / r.pruebas as f64, 2)
                ),
                format!("{} σ", coma(r.margen, 1)),
                format!("{}-{} %", coma(100.0 * r.ic.0, 2), coma(100.0 * r.ic.1, 2)),
            )
        };
        md.push_str(&format!(
            "| {} | {} | {} | {} % ({}) | {} | - | {} | {} |\n",
            r.ataque,
            r.parametro,
            ac,
            coma(100.0 * r.falsas as f64 / r.pruebas as f64, 2),
            r.falsas,
            mg,
            ic,
            if r.cumple { "sí" } else { "no" }
        ));
    }
    md.push_str(&format!(
        "\nInvisibilidad: PSNR medio {} dB, SSIM medio {}, peor escena {} ({} dB). Velocidad 12 MP: {} ms.\n\n\
         | Escena | PSNR medio | SSIM medio | PSNR mínimo | SSIM mínimo |\n|---|---|---|---|---|\n",
        coma(psnr_medio, 2),
        coma(ssim_medio, 4),
        peor.0,
        coma(peor.1, 2),
        coma(ms12, 0)
    ));
    for x in &inv {
        md.push_str(&format!(
            "| {} | {} dB | {} | {} dB | {} |\n",
            x.0,
            coma(x.1, 2),
            coma(x.2, 4),
            coma(x.3, 2),
            coma(x.4, 4)
        ));
    }
    let sufijo = if a.solo.is_some() { "-parcial" } else { "" };
    std::fs::write(format!("salidas/bench-{VERSION}{sufijo}.csv"), csv).expect("escribir CSV");
    std::fs::write(format!("salidas/bench-{VERSION}{sufijo}.md"), &md).expect("escribir markdown");
    println!("{md}");

    let filas_ok = resultados.iter().all(|r| r.cumple);
    if a.exigir_metas && !(filas_ok && inv_cumple) {
        eprintln!("traze-bench: hay metas sin cumplir");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn wilson_conocido() {
        let (lo, hi) = wilson(9_600, 10_000);
        assert!((lo - 0.9560).abs() < 1e-3 && (hi - 0.9637).abs() < 1e-3);
        assert_eq!(wilson(0, 0), (0.0, 0.0));
    }

    #[test]
    fn semilla_no_depende_del_orden_de_filas() {
        assert_eq!(
            semilla_prueba(1, "jpeg-50", 3),
            semilla_prueba(1, "jpeg-50", 3)
        );
        assert_ne!(
            semilla_prueba(1, "jpeg-50", 3),
            semilla_prueba(1, "jpeg-75", 3)
        );
        assert_ne!(
            semilla_prueba(1, "jpeg-50", 3),
            semilla_prueba(2, "jpeg-50", 3)
        );
    }

    #[test]
    fn una_prueba_acierta_sin_ataque() {
        let f = &filas()[0];
        let p = una_prueba(f, SEMILLA_BASE, 0, &[Ataque::Ninguno]);
        assert!(p.acierto && !p.falsa);
    }
}
