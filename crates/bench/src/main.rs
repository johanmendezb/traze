//! Benchmark de Traze. Corre con un solo comando y semilla fija; con `--exigir-metas` sale con
//! código 1 si alguna fila queda bajo su meta (así falla la CI). Formato en docs/BENCHMARK.md.

mod filas;
mod integracion;
mod velocidad;
mod video;

use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use clap::Parser;
use filas::{llave_prueba, material, semilla_prueba, una_prueba, Fila, Prueba, COMPRADORES};
use traze_attacks::Ataque;
use traze_core::{
    acusar::{
        calibracion::{umbral_empirico, UMBRAL_INICIAL_SIGMA},
        Codigo,
    },
    capas, color, imagen, metricas,
    rng::Rng,
    IdContenido, Modo,
};
use traze_synth::Escena;

/// Semilla base publicada. La medición usa semillas derivadas de esta, nunca las de calibración.
pub const SEMILLA_BASE: u64 = 20_261_213;
/// Semillas de calibración: rango separado del de medición (DEC-009). El umbral de H1 no se calibra
/// (sale de una cota), pero los ajustes de parámetros se prueban con esta (`--calibracion`).
pub const SEMILLA_CALIBRACION: u64 = 0xCA11_B000_0000_0000;

const VERSION: &str = "h5";
const VERSION_VIDEO: &str = "h5";
const VERSION_INTEGRACION: &str = "h6";
const LADO: u32 = 256;
const META_FALSAS: f64 = 0.001;
const META_MS_12MP: f64 = 300.0;
/// Error de la geometría ciega en el 99 % de las pruebas sin JPEG: relativo en escala, grados en
/// rotación.
const META_ERROR: (f64, f64) = (0.01, 0.2);
/// Meta interna de la detección ciega de una copia marcada de 12 MP.
const META_MS_CIEGO_12MP: f64 = 2000.0;
/// Error de esquina de la perspectiva, sobre el lado corto, que debe cumplir el 99 % de las capturas.
const META_ESQUINA: f64 = 0.01;
const MODOS: [Modo; 2] = [Modo::Ciego, Modo::Informado];
/// Pruebas por fila de la corrida rápida, la de cada commit en la CI.
const PRUEBAS_RAPIDAS: usize = 200;
/// Pruebas rápidas de las filas sin culpable. No tienen aciertos que decidir, y ni con 200 se
/// demuestra un 0,1 %: aquí solo se busca un defecto grueso. Son las más lentas, porque agotan la
/// búsqueda.
const PRUEBAS_RAPIDAS_SIN_CULPABLE: usize = 40;
/// Filas que la corrida rápida salta: otra más dura cubre lo mismo.
const CUBIERTAS_POR_OTRA: [&str; 7] = [
    "recorte-10",
    "recorte-25",
    "jpeg-95",
    "jpeg-85",
    "combo-recorte-jpeg",
    "cien-ninguno",
    "plana-ninguno",
];
/// Archivos por caso en la tabla de inocentes de la corrida rápida.
const INOCENTES_RAPIDOS: usize = 40;
/// Pruebas con el original en las filas de H5, cuya meta es a ciegas: buscar todo en 1080x1350 toma segundos por
/// prueba. Sin falsas en 3.000, la tasa queda bajo 0,1 % con 95 % de confianza.
const H5_INFORMADAS: usize = 3000;
/// Filas de H5 que la corrida rápida salta, y el modo informado: otra más dura cubre lo mismo.
const H5_CUBIERTAS: [&str; 6] = [
    "msj-simple",
    "msj-doble",
    "pantalla-leve",
    "pantalla-moire",
    "banda-recorte",
    "h5-contenido",
];
/// Hasta aquí se amplía en la corrida rápida una fila que 200 pruebas no deciden.
const PRUEBAS_AMPLIADAS: usize = 1000;

/// Tabla aparte con tamaños reales: (ancho, alto, pruebas por fila).
const TAMANOS: [(u32, u32, usize); 2] = [(1080, 1350, 2000), (4000, 3000, 120)];
const FILAS_TAMANOS: [&str; 23] = [
    "ninguno",
    "recorte-50",
    "recorte-75",
    "escala-0.5",
    "jpeg-50",
    "combo-recorte-jpeg",
    "combo-escala-jpeg",
    "combo-recorte-escala",
    "combo-rotacion-recorte",
    "geometria-al-azar",
    "volteo",
    "plana-jpeg-75",
    "mezcla-promedio-3",
    "mezcla-regiones-3",
    "mezcla-ponderada-3",
    "mezcla-jpeg",
    "mezcla-escala",
    "limpio-jpeg-75",
    "limpio-plantilla-ajena",
    "original-equivocado",
    "registro-forzado",
    "mezcla-limpia",
    "mezcla-contenido",
];

#[derive(Parser)]
#[command(name = "traze-bench", about = "Tabla de benchmark de Traze")]
struct Args {
    #[arg(long, default_value_t = SEMILLA_BASE)]
    semilla: u64,
    /// Usa la semilla de calibración, para probar cambios sin mirar la medición.
    #[arg(long, conflicts_with = "semilla")]
    calibracion: bool,
    /// 200 pruebas por fila en lugar de 10.000, 40 en las que no tienen culpable. Una fila que 200 no deciden se mide con 1.000.
    #[arg(long)]
    rapido: bool,
    /// Sale con código 1 si alguna fila, la invisibilidad o la velocidad queda bajo su meta.
    #[arg(long)]
    exigir_metas: bool,
    /// Solo las filas cuyo identificador empieza así (ninguno, recorte, escala, jpeg, combo,
    /// rotacion, geometria, volteo, cien, plana, mezcla, limpio, llave, original, registro).
    #[arg(long)]
    solo: Option<String>,
    /// Reparte las filas entre varias máquinas: `1/2` corre la primera mitad y las tablas comunes, `2/2` el
    /// resto. Vale para imagen, video, pantalla e integración.
    #[arg(long, value_parser = leer_parte, conflicts_with_all = ["tamanos", "solo", "limites"])]
    parte: Option<(usize, usize)>,
    /// Imprime los fallos de cada fila por escena.
    #[arg(long)]
    detalle: bool,
    /// Tabla de tamaños reales (1080x1350 y 4000x3000) en lugar de la de 256x256.
    #[arg(long)]
    tamanos: bool,
    /// Filas de pantalla, mensajería y capas borrables (H5) en lugar de las de imagen.
    #[arg(long, conflicts_with_all = ["video", "tamanos"])]
    pantalla: bool,
    /// Filas de video en lugar de las de imagen.
    #[arg(long)]
    video: bool,
    /// Filas de video tras el códec propio.
    #[arg(long, conflicts_with_all = ["video", "tamanos", "parte", "pantalla"])]
    codec: bool,
    /// Filas de H6: códec propio, tres capas y llaves.
    #[arg(long, conflicts_with_all = ["video", "tamanos", "pantalla", "codec"])]
    integracion: bool,
    /// Filas de video tras AV1. Solo con la función `av1`.
    #[cfg(feature = "av1")]
    #[arg(long, conflicts_with_all = ["video", "tamanos", "parte", "pantalla", "codec", "integracion"])]
    av1: bool,
    /// Con `--video`, casos fuera de la tabla que muestran dónde deja de funcionar.
    #[arg(long, requires = "video")]
    limites: bool,
    /// Solo los tiempos: 12 MP, o 1080p con `--video`.
    #[arg(long)]
    velocidad: bool,
    /// Pruebas por fila, para iterar. La tabla de cierre usa siempre las de la corrida completa.
    #[arg(long)]
    pruebas: Option<usize>,
    /// Número de hilos (por defecto, todos los núcleos).
    #[arg(long)]
    hilos: Option<usize>,
}

impl Args {
    /// Si la fila `i` de las elegidas va en esta parte.
    fn le_toca(&self, i: usize) -> bool {
        self.parte.is_none_or(|(k, n)| i % n == k - 1)
    }

    /// Si toca correr las tablas que no son de una fila.
    fn con_comunes(&self) -> bool {
        self.solo.is_none() && self.parte.is_none_or(|p| p.0 == 1)
    }

    fn sufijo(&self) -> &'static str {
        if self.solo.is_some() || self.parte.is_some() {
            "-parcial"
        } else {
            ""
        }
    }
}

fn leer_parte(s: &str) -> Result<(usize, usize), String> {
    s.split_once('/')
        .and_then(|(k, n)| Some((k.parse().ok()?, n.parse().ok()?)))
        .filter(|(k, n)| (1..=*n).contains(k))
        .ok_or_else(|| "se espera algo como 1/2".into())
}

fn en_paralelo<T: Send>(n: usize, hilos: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let siguiente = AtomicUsize::new(0);
    let mut todas: Vec<(usize, T)> = std::thread::scope(|s| {
        let manijas: Vec<_> = (0..hilos.max(1))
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
        manijas
            .into_iter()
            .flat_map(|m| m.join().unwrap())
            .collect()
    });
    todas.sort_by_key(|p| p.0);
    todas.into_iter().map(|p| p.1).collect()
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

struct Resultado<'a> {
    fila: &'a Fila,
    modo: Modo,
    pruebas: usize,
    aciertos: usize,
    falsas: usize,
    /// Mediana de (puntaje máximo menos umbral). En filas sin culpable es negativa.
    margen: f64,
    ic: (f64, f64),
    cumple: bool,
    /// Errores de escala y de rotación de cada prueba. Infinitos si no hubo geometría.
    errores: Vec<(f64, f64)>,
    /// Coludidos reales acusados por prueba, en promedio, y pruebas en que cayeron todos.
    identificados: f64,
    todos: usize,
    /// Inocente de mayor puntaje en cada prueba.
    inocentes: Vec<f64>,
    /// Error de esquina de cada prueba. Infinito si no hubo geometría.
    esquinas: Vec<f64>,
}

fn nombre(m: Modo) -> &'static str {
    match m {
        Modo::Informado => "informado",
        _ => "ciego",
    }
}

/// Percentil 99 de los errores de escala y de rotación.
fn p99(errores: &[(f64, f64)]) -> (f64, f64) {
    let p = |f: fn(&(f64, f64)) -> f64| {
        let mut v: Vec<f64> = errores.iter().map(f).collect();
        v.sort_by(|a, b| a.total_cmp(b));
        v.get((v.len() * 99).div_ceil(100).saturating_sub(1))
            .copied()
            .unwrap_or(f64::NAN)
    };
    (p(|e| e.0), p(|e| e.1))
}

fn coma(v: f64, dec: usize) -> String {
    format!("{v:.dec$}").replace('.', ",")
}

fn pct(k: usize, n: usize) -> f64 {
    100.0 * k as f64 / n as f64
}

/// La muestra no decide: la tasa medida llega a la meta y su intervalo no. Con 200 pruebas pasa
/// desde 4 fallos, que una fila de 99 % da una de cada siete veces. Con falsas o con la tasa bajo la
/// meta no hay segunda oportunidad.
fn indecisa(aciertos: usize, falsas: usize, n: usize, meta: f64) -> bool {
    falsas == 0 && aciertos as f64 >= meta * n as f64 && wilson(aciertos, n).0 < meta
}

fn correr_fila<'a>(
    a: &Args,
    f: &'a Fila,
    modo: Modo,
    n: usize,
    lados: (u32, u32),
    hilos: usize,
    ataques: &[Ataque],
) -> Resultado<'a> {
    let t0 = Instant::now();
    let p: Vec<Prueba> = en_paralelo(n, hilos, |i| {
        una_prueba(f, modo, a.semilla, i as u64, lados, ataques)
    });
    resumir(a, f, modo, &p, t0)
}

/// Percentil 99 del error de esquina, para la salida de progreso.
fn esquinas_txt(p: &[Prueba], f: &Fila) -> String {
    if !f.es_h5() || f.sin_culpable() {
        return String::new();
    }
    let mut v: Vec<f64> = p.iter().filter_map(|p| p.esquina).collect();
    v.sort_by(f64::total_cmp);
    let i = (v.len() * 99).div_ceil(100).max(1) - 1;
    v.get(i).map_or(String::new(), |e| {
        format!("  esquina p99 {:.2} %", 100.0 * e)
    })
}

fn resumir<'a>(a: &Args, f: &'a Fila, modo: Modo, p: &[Prueba], t0: Instant) -> Resultado<'a> {
    let n = p.len();
    let aciertos = p.iter().filter(|p| p.acierto).count();
    let falsas = p.iter().filter(|p| p.falsa).count();
    let nulos = p.iter().filter(|p| p.puntaje == 0.0).count();
    let mut m: Vec<f64> = p.iter().map(|p| p.puntaje - p.umbral).collect();
    let margen = mediana(&mut m);
    let ic = wilson(aciertos, n);
    let cumple = falsas as f64 / n as f64 <= META_FALSAS && (f.sin_culpable() || ic.0 >= f.meta());
    let errores: Vec<(f64, f64)> = if f.sin_culpable() {
        Vec::new()
    } else {
        let sin = (f64::INFINITY, f64::INFINITY);
        p.iter().map(|p| p.error.unwrap_or(sin)).collect()
    };
    let identificados = p.iter().map(|p| p.identificados).sum::<usize>() as f64 / n as f64;
    let todos = p.iter().filter(|p| p.identificados == f.copias).count();
    let e = p99(&errores);
    eprintln!(
        "  {:<22} {:<9} aciertos {:>6.2} %  falsas {:>3}  margen {:>5.1} (mín {:>5.1}, máx {:>5.1})  {}{}  ({:.0} s){}{}{}",
        f.id,
        nombre(modo),
        pct(aciertos, n),
        falsas,
        margen,
        m[0],
        m[n - 1],
        if cumple { "cumple" } else { "NO CUMPLE" },
        if e.0.is_finite() { format!("  p99 {:.2} % {:.2}°", 100.0 * e.0, e.1) } else { String::new() },
        t0.elapsed().as_secs_f64(),
        esquinas_txt(p, f),
        if nulos > 0 { format!("  {nulos} sin residuo") } else { String::new() },
        if f.copias > 1 && !f.sin_culpable() {
            format!("  identificados {identificados:.2}, todos {:.1} %", pct(todos, n))
        } else {
            String::new()
        }
    );
    if a.detalle {
        for (ei, e) in Escena::TODAS.iter().enumerate() {
            let de: Vec<&Prueba> = p.iter().filter(|p| p.escena == ei).collect();
            let fallos = de.iter().filter(|p| !p.acierto && !f.sin_culpable());
            eprintln!(
                "      {:<10} pruebas {:>5}  fallos {:>5}  falsas {:>3}",
                e.nombre(),
                de.len(),
                fallos.count(),
                de.iter().filter(|p| p.falsa).count()
            );
        }
    }
    Resultado {
        fila: f,
        modo,
        pruebas: n,
        aciertos,
        falsas,
        margen,
        ic,
        cumple,
        errores,
        identificados,
        todos,
        inocentes: p.iter().map(|p| p.inocente).collect(),
        esquinas: if f.sin_culpable() {
            Vec::new()
        } else {
            let v = p.iter().map(|p| p.esquina.unwrap_or(f64::INFINITY));
            v.collect()
        },
    }
}

/// Corre las filas elegidas en los dos modos.
fn correr<'a>(
    a: &Args,
    filas: &[&'a Fila],
    n: usize,
    lados: (u32, u32),
    hilos: usize,
    ataques: &[Ataque],
) -> Vec<Resultado<'a>> {
    filas
        .iter()
        .flat_map(|f| MODOS.map(|m| (*f, m)))
        .filter(|(f, m)| f.en_modo(*m) && !(a.rapido && f.es_h5() && *m == Modo::Informado))
        .map(|(f, m)| {
            let n = if a.rapido && f.sin_culpable() {
                n.min(PRUEBAS_RAPIDAS_SIN_CULPABLE)
            } else if f.es_h5() && m == Modo::Informado {
                n.min(H5_INFORMADAS)
            } else {
                n
            };
            let r = correr_fila(a, f, m, n, lados, hilos, ataques);
            let ampliar = a.rapido
                && a.pruebas.is_none()
                && (n == PRUEBAS_RAPIDAS || f.es_h5())
                && !f.sin_culpable()
                && indecisa(r.aciertos, r.falsas, n, f.meta());
            if !ampliar {
                return r;
            }
            eprintln!("  {n} pruebas no deciden esta fila: se mide con {PRUEBAS_AMPLIADAS}");
            correr_fila(a, f, m, PRUEBAS_AMPLIADAS, lados, hilos, ataques)
        })
        .collect()
}

/// Error p99 de la geometría ciega sobre todas las pruebas sin JPEG, y si cumple.
fn precision(rs: &[Resultado]) -> (String, bool) {
    let e: Vec<(f64, f64)> = rs
        .iter()
        .filter(|r| r.modo == Modo::Ciego && !r.fila.con_jpeg())
        .flat_map(|r| r.errores.iter().copied())
        .collect();
    if e.is_empty() {
        return (String::new(), true);
    }
    let p = p99(&e);
    let t = format!(
        "Error de la geometría ciega en {} pruebas sin JPEG, fallos incluidos: escala p99 {} %, rotación p99 {}°.\n",
        e.len(),
        coma(100.0 * p.0, 2),
        coma(p.1, 3)
    );
    (t, p.0 < META_ERROR.0 && p.1 < META_ERROR.1)
}

fn tabla_csv(rs: &[Resultado]) -> String {
    let mut csv = String::from("ataque,parametro,modo,pruebas,aciertos_pct,falsas_pct,margen_sigma_mediana,intervalo_95_aciertos,meta_aciertos,meta_falsas,cumple,identificados,todos_pct,peor_inocente\n");
    for r in rs {
        let (ac, ic, meta) = if r.fila.sin_culpable() {
            Default::default()
        } else {
            (
                format!("{:.2}", pct(r.aciertos, r.pruebas)),
                format!("{:.2}-{:.2}", 100.0 * r.ic.0, 100.0 * r.ic.1),
                format!("{:.0}", 100.0 * r.fila.meta()),
            )
        };
        let _ = writeln!(
            csv,
            "{},\"{}\",{},{},{ac},{:.2},{:.2},{ic},{meta},{:.1},{},{},{:.2}",
            r.fila.ataque,
            r.fila.parametro,
            nombre(r.modo),
            r.pruebas,
            pct(r.falsas, r.pruebas),
            r.margen,
            100.0 * META_FALSAS,
            if r.cumple { "si" } else { "no" },
            if r.fila.copias > 1 && !r.fila.sin_culpable() {
                format!("{:.2},{:.2}", r.identificados, pct(r.todos, r.pruebas))
            } else {
                ",".into()
            },
            r.inocentes.iter().copied().fold(0.0, f64::max)
        );
    }
    csv
}

fn tabla_md(rs: &[Resultado]) -> String {
    let mut md = String::from(
        "| Ataque | Parámetro | Ciego: aciertos (IC 95 %) | Ciego: falsas | Ciego: margen | Informado: aciertos (IC 95 %) | Informado: falsas | Informado: margen | Cumple |\n|---|---|---|---|---|---|---|---|---|\n",
    );
    let mut i = 0;
    while i < rs.len() {
        let f = rs[i].fila;
        let grupo: Vec<&Resultado> = rs[i..].iter().take_while(|r| r.fila.id == f.id).collect();
        i += grupo.len();
        let _ = write!(md, "| {} | {} |", f.ataque, f.parametro);
        for m in MODOS {
            let Some(r) = grupo.iter().find(|r| r.modo == m) else {
                md.push_str(" - | - | - |");
                continue;
            };
            if f.sin_culpable() {
                md.push_str(" - |");
            } else {
                let _ = write!(
                    md,
                    " {} % ({}-{}) |",
                    coma(pct(r.aciertos, r.pruebas), 2),
                    coma(100.0 * r.ic.0, 2),
                    coma(100.0 * r.ic.1, 2)
                );
            }
            let _ = write!(
                md,
                " {} % ({}) |",
                coma(pct(r.falsas, r.pruebas), 2),
                r.falsas
            );
            if f.sin_culpable() {
                md.push_str(" - |");
            } else {
                let _ = write!(md, " {} σ |", coma(r.margen, 1));
            }
        }
        // Con pocas pruebas el intervalo puede no decidir, y 0 falsas en n pruebas solo acotan la
        // tasa a 3/n con 95 % de confianza.
        let bien = |r: &&Resultado| r.cumple && 3.0 / r.pruebas as f64 <= META_FALSAS;
        let compatible =
            |r: &&Resultado| r.falsas == 0 && (f.sin_culpable() || r.ic.1 >= r.fila.meta());
        let _ = writeln!(
            md,
            " {} |",
            if grupo.iter().all(bien) {
                "sí"
            } else if grupo.iter().all(compatible) {
                "sin pruebas suficientes"
            } else {
                "no"
            }
        );
    }
    md
}

/// En las mezclas, a cuántos de los coludidos reales se identifica.
fn tabla_coludidos(rs: &[Resultado]) -> String {
    let mut t = String::new();
    for r in rs
        .iter()
        .filter(|r| r.fila.copias > 1 && !r.fila.sin_culpable())
    {
        if t.is_empty() {
            t.push_str("| Mezcla | Parámetro | Modo | Coludidos identificados por prueba | Pruebas con todos |\n|---|---|---|---|---|\n");
        }
        let _ = writeln!(
            t,
            "| {} | {} | {} | {} de {} | {} % |",
            r.fila.ataque,
            r.fila.parametro,
            nombre(r.modo),
            coma(r.identificados, 2),
            r.fila.copias,
            coma(pct(r.todos, r.pruebas), 2)
        );
    }
    if !t.is_empty() {
        t.push('\n');
    }
    t
}

/// PSNR y SSIM por escena. Devuelve el texto y si cumple las metas.
fn invisibilidad(a: &Args, por_escena: usize, lados: (u32, u32), hilos: usize) -> (String, bool) {
    let mut filas = String::new();
    let (mut sp, mut ss, mut peor) = (0.0, 0.0, (f64::INFINITY, ""));
    for (ei, e) in Escena::TODAS.iter().enumerate() {
        let v = en_paralelo(por_escena, hilos, |i| {
            let s = semilla_prueba(a.semilla, "invisibilidad", (ei * 100_000 + i) as u64);
            let mut rng = Rng::con_semilla(s);
            let o = traze_synth::imagen(*e, lados.0, lados.1, &mut rng);
            let llave = llave_prueba(&mut rng);
            let id = (rng.siguiente() % COMPRADORES) as u16;
            let m = capas::marcar_rgb(&o, id, &llave, &IdContenido::de_bytes(o.as_raw()));
            let (yo, ym) = (color::luminancia(&o), color::luminancia(&m));
            (metricas::psnr(&yo, &ym).min(99.0), metricas::ssim(&yo, &ym))
        });
        let n = v.len() as f64;
        let (p, s) = (
            v.iter().map(|x| x.0).sum::<f64>() / n,
            v.iter().map(|x| x.1).sum::<f64>() / n,
        );
        let min = |f: fn(&(f64, f64)) -> f64| v.iter().map(f).fold(f64::INFINITY, f64::min);
        let _ = writeln!(
            filas,
            "| {} | {} dB | {} | {} dB | {} |",
            e.nombre(),
            coma(p, 2),
            coma(s, 4),
            coma(min(|x| x.0), 2),
            coma(min(|x| x.1), 4)
        );
        sp += p / 6.0;
        ss += s / 6.0;
        if p < peor.0 {
            peor = (p, e.nombre());
        }
    }
    let texto = format!(
        "Invisibilidad en {}x{} ({por_escena} imágenes por escena): PSNR medio {} dB, SSIM medio {}, peor escena {} ({} dB).\n\n\
         | Escena | PSNR medio | SSIM medio | PSNR mínimo | SSIM mínimo |\n|---|---|---|---|---|\n{filas}",
        lados.0,
        lados.1,
        coma(sp, 2),
        coma(ss, 4),
        peor.1,
        coma(peor.0, 2),
    );
    (texto, sp >= 40.0 && ss >= 0.98 && peor.0 >= 38.0)
}

/// Casos en los que se mira a los inocentes: archivos sin huella que buscar y copias reales, solas y
/// mezcladas, donde los inocentes son todos los que no recibieron ninguna.
const CASOS_INOCENTES: [&str; 9] = [
    "limpio-jpeg-75",
    "llave-equivocada",
    "original-equivocado",
    "ninguno",
    "mezcla-promedio-2",
    "mezcla-regiones-2",
    "mezcla-promedio-3",
    "mezcla-regiones-3",
    "mezcla-jpeg",
];
/// Histograma de inocentes: desde -6 σ, en pasos de 0,5.
const BARRAS: usize = 25;

/// Suma de puntajes de inocentes, para media, varianza, colas e histograma.
#[derive(Clone)]
struct Reunion {
    n: f64,
    suma: f64,
    cuadrados: f64,
    colas: [f64; 3],
    maximo: f64,
    /// El mismo máximo en la escala con cota, la que se compara con el umbral.
    maximo_cota: f64,
    /// El máximo una vez quitados los culpables, para buscar al siguiente.
    maximo_tras: f64,
    barras: [f64; BARRAS],
}

impl Reunion {
    fn nueva() -> Self {
        Self {
            n: 0.0,
            suma: 0.0,
            cuadrados: 0.0,
            colas: [0.0; 3],
            maximo: 0.0,
            maximo_cota: 0.0,
            maximo_tras: 0.0,
            barras: [0.0; BARRAS],
        }
    }
    fn agregar(&mut self, u: f64) {
        self.n += 1.0;
        self.suma += u;
        self.cuadrados += u * u;
        for (c, t) in self.colas.iter_mut().zip([3.0, 4.0, 4.75]) {
            *c += (u > t) as u8 as f64;
        }
        self.maximo = self.maximo.max(u);
        let k = ((u + 6.0) * 2.0).floor().clamp(0.0, BARRAS as f64 - 1.0);
        self.barras[k as usize] += 1.0;
    }
    fn juntar(mut self, o: &Self) -> Self {
        self.n += o.n;
        self.suma += o.suma;
        self.cuadrados += o.cuadrados;
        for (a, b) in self.colas.iter_mut().zip(o.colas) {
            *a += b;
        }
        for (a, b) in self.barras.iter_mut().zip(o.barras) {
            *a += b;
        }
        self.maximo = self.maximo.max(o.maximo);
        self.maximo_cota = self.maximo_cota.max(o.maximo_cota);
        self.maximo_tras = self.maximo_tras.max(o.maximo_tras);
        self
    }
}

/// Comprueba el sigma sobre inocentes, en la geometría del registro y sin búsqueda con la llave.
///
/// El puntaje es el simétrico con su desviación exacta: si es correcto, un inocente tiene media 0 y
/// varianza 1 en un archivo limpio y también en una mezcla.
fn inocentes(a: &Args, filas: &[Fila], n: usize, hilos: usize) -> String {
    let mut t = format!(
        "Puntaje de inocentes, {n} archivos por caso y todos los compradores que no recibieron ninguna copia, sin búsqueda de geometría con la llave. \"Con cota\" es la escala que se compara con el umbral. La última columna repite el máximo después de quitar a los culpables reales.\n\n\
         | Caso | Media | Varianza | Sobre 3 σ | Sobre 4 σ | Sobre 4,75 σ | Máximo | Máximo con cota | Máximo al buscar al siguiente |\n|---|---|---|---|---|---|---|---|---|\n\
         | gaussiana ideal | 0 | 1 | 1,3e-3 | 3,2e-5 | 1,0e-6 | - | - | - |\n"
    );
    let mut columnas = Vec::new();
    for (modo, id) in MODOS.iter().flat_map(|m| CASOS_INOCENTES.map(|c| (*m, c))) {
        let Some(f) = filas.iter().find(|f| f.id == id) else {
            continue;
        };
        let v = en_paralelo(n, hilos, |i| {
            // Índices propios: no repite las pruebas de la tabla.
            let m = material(f, a.semilla, 1_000_000 + i as u64, (LADO, LADO), &[]);
            let mut r = Reunion::nueva();
            let suaves = if modo == Modo::Ciego {
                imagen::suaves_ciegos_sin_busqueda(&m.sospechosa, &m.contenido, &m.llave)
            } else {
                imagen::suaves_sin_busqueda(&m.sospechosa, &m.original, &m.contenido, &m.llave)
            };
            let Some(z) = suaves else { return r };
            let codigo = Codigo::de_llave(&m.llave, &m.contenido);
            let (Some(p), Some(q)) = (codigo.puntajes_sin_cota(&z), codigo.puntajes(&z)) else {
                return r;
            };
            let culpables: Vec<usize> = m.compradores.iter().map(|c| *c as usize).collect();
            let tras = (!f.sin_culpable())
                .then(|| codigo.puntajes_sin_cota_tras(&z, &culpables))
                .flatten();
            for j in 0..COMPRADORES as usize {
                if f.sin_culpable() || !m.compradores.contains(&(j as u64)) {
                    r.agregar(p[j]);
                    r.maximo_cota = r.maximo_cota.max(q[j]);
                    r.maximo_tras = r.maximo_tras.max(tras.as_ref().map_or(0.0, |t| t[j]));
                }
            }
            r
        });
        let r = v.iter().fold(Reunion::nueva(), Reunion::juntar);
        let media = r.suma / r.n;
        let cola = |k: usize| format!("{:.1e}", r.colas[k] / r.n).replace('.', ",");
        let _ = writeln!(
            t,
            "| {}: {}, {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            nombre(modo),
            f.ataque.to_lowercase(),
            f.parametro,
            coma(media, 3),
            coma(r.cuadrados / r.n - media * media, 3),
            cola(0),
            cola(1),
            cola(2),
            coma(r.maximo, 2),
            coma(r.maximo_cota, 2),
            if f.sin_culpable() {
                "-".into()
            } else {
                coma(r.maximo_tras, 2)
            }
        );
        columnas.push((f.copias, f.sin_culpable(), r));
    }
    let reunir = |f: &dyn Fn(usize, bool) -> bool| {
        (columnas.iter().filter(|c| f(c.0, c.1))).fold(Reunion::nueva(), |s, c| s.juntar(&c.2))
    };
    let grupos = [
        reunir(&|_, limpio| limpio),
        reunir(&|k, limpio| k == 1 && !limpio),
        reunir(&|k, limpio| k == 2 && !limpio),
        reunir(&|k, limpio| k == 3 && !limpio),
    ];
    t.push_str("\nHistograma de inocentes, los dos modos juntos. Fracción de puntajes en cada tramo de 0,5 σ.\n\n| Tramo | Gaussiana | Sin huella que buscar | Copia única | Mezcla de 2 | Mezcla de 3 |\n|---|---|---|---|---|---|\n");
    for k in 0..BARRAS - 1 {
        let lo = k as f64 / 2.0 - 6.0;
        if grupos.iter().all(|g| g.barras[k] == 0.0) {
            continue;
        }
        let _ = write!(
            t,
            "| {} a {} | {} |",
            coma(lo, 1),
            coma(lo + 0.5, 1),
            format!("{:.1e}", masa_gaussiana(lo, lo + 0.5)).replace('.', ",")
        );
        for g in &grupos {
            let v = format!("{:.1e}", g.barras[k] / g.n).replace('.', ",");
            let _ = write!(t, " {v} |");
        }
        t.push('\n');
    }
    let total: Vec<String> = grupos.iter().map(|g| format!("{:.0}", g.n)).collect();
    let _ = writeln!(t, "| puntajes | - | {} |", total.join(" | "));
    t
}

/// Probabilidad de que una gaussiana caiga entre `a` y `b` (regla de Simpson).
fn masa_gaussiana(a: f64, b: f64) -> f64 {
    let f = |x: f64| (-x * x / 2.0).exp() / (2.0 * std::f64::consts::PI).sqrt();
    let h = (b - a) / 100.0;
    (0..50)
        .map(|i| {
            let x = a + 2.0 * i as f64 * h;
            h / 3.0 * (f(x) + 4.0 * f(x + h) + f(x + 2.0 * h))
        })
        .sum()
}

/// Umbral empírico: el inocente más alto de cada detección completa, con toda la búsqueda de geometría,
/// y el cuantil que deja una acusación falsa por cada mil archivos. Se compara con el umbral en uso,
/// que sale de la cota. Solo es una calibración si la corrida usa `--calibracion`.
fn umbrales(rs: &[Resultado], calibracion: bool) -> String {
    let mut t = format!(
        "Umbral, {}. Por detección completa, el inocente de mayor puntaje en la hipótesis elegida.\n\n| Grupo | Detecciones | Umbral empírico para 1 en 1.000 | Peor inocente | Umbral en uso |\n|---|---|---|---|---|\n",
        if calibracion {
            "semillas de calibración"
        } else {
            "semillas de medición (comprobación, no calibra)"
        }
    );
    for modo in MODOS {
        // Con 100 candidatos el umbral es otro.
        let de = |f: &dyn Fn(&Fila) -> bool| -> Vec<f64> {
            rs.iter()
                .filter(|r| r.modo == modo && r.fila.candidatos == 1 && f(r.fila))
                .flat_map(|r| r.inocentes.iter().copied())
                .collect()
        };
        let uso = if modo == Modo::Ciego {
            imagen::umbral_ciego(1, 1)
        } else {
            imagen::umbral(1)
        };
        for (que, v) in [
            ("sin culpable", de(&|f| f.sin_culpable())),
            ("copia única", de(&|f| !f.sin_culpable() && f.copias == 1)),
            ("mezcla de 2", de(&|f| !f.sin_culpable() && f.copias == 2)),
            ("mezcla de 3", de(&|f| !f.sin_culpable() && f.copias == 3)),
        ] {
            let _ = writeln!(
                t,
                "| {}: {que} | {} | {} | {} σ | {} σ |",
                nombre(modo),
                v.len(),
                umbral_empirico(&v, META_FALSAS).map_or("-".into(), |u| coma(u, 2) + " σ"),
                coma(v.iter().copied().fold(0.0, f64::max), 2),
                coma(uso, 2)
            );
        }
    }
    let _ = writeln!(
        t,
        "\nUmbral de partida del plan: {} σ.",
        coma(UMBRAL_INICIAL_SIGMA, 2)
    );
    t
}

fn texto_velocidad(t: &velocidad::Tiempos) -> String {
    let mut s = format!(
        "Velocidad en 4000x3000 (12 MP), un hilo, medianas. Embebido de RGB8 a RGB8: {} ms.\n\n| Etapa del embebido | ms |\n|---|---|\n",
        coma(t.embebido_ms, 0)
    );
    for (n, ms) in &t.etapas {
        let _ = writeln!(s, "| {n} | {} |", coma(*ms, 1));
    }
    s.push_str("\n| Detección | Ciega, ms | Informada, ms |\n|---|---|---|\n");
    for (n, ciega, informada) in &t.deteccion {
        let _ = writeln!(s, "| {n} | {} | {} |", coma(*ciega, 0), coma(*informada, 0));
    }
    s
}

fn escribir(nombre: &str, contenido: &str) {
    std::fs::create_dir_all("salidas").expect("crear salidas/");
    std::fs::write(format!("salidas/{nombre}"), contenido).expect("escribir la salida");
}

/// Tabla de tamaños reales. Con tan pocas pruebas no demuestra una tasa de falsas de 0,1 %: el
/// texto declara el límite que sí permite.
fn tamanos(a: &Args, todas: &[Fila], ataques: &[Ataque], hilos: usize) -> bool {
    let mut md = format!(
        "# Benchmark {VERSION}, tamaños reales\n\nSemilla {}.\n",
        a.semilla
    );
    let mut ok = true;
    let grandes = filas::filas_h5_grandes();
    for (w, h, n) in TAMANOS {
        let n = a.pruebas.unwrap_or(if a.rapido { n / 10 } else { n });
        // Con imágenes grandes manda la memoria: menos hilos.
        let hilos = if w > 2000 { hilos.min(8) } else { hilos };
        eprintln!("{w}x{h}, {n} pruebas por fila, {hilos} hilos");
        let elegidas: Vec<&Fila> = (todas.iter())
            .filter(|f| FILAS_TAMANOS.contains(&f.id.as_str()))
            .chain(grandes.iter().filter(|_| w > 2000))
            .filter(|f| a.solo.as_ref().is_none_or(|s| f.id.starts_with(s)))
            .collect();
        let rs = correr(a, &elegidas, n, (w, h), hilos, ataques);
        let total: usize = rs.iter().map(|r| r.pruebas).sum();
        let falsas: usize = rs.iter().map(|r| r.falsas).sum();
        // Aquí se exige que no haya falsas y que el IC no descarte la meta de aciertos.
        ok &= falsas == 0
            && rs
                .iter()
                .all(|r| r.fila.sin_culpable() || r.ic.1 >= r.fila.meta());
        let _ = write!(
            md,
            "\n## {w}x{h}\n\n{n} pruebas por fila. Con 0 falsas en {n} pruebas, la tasa real de una fila está bajo {} % con 95 % de confianza; juntando las {total} de la tabla, {falsas} falsas (límite {} % si son 0). No alcanza para afirmar 0,1 % por fila.\n\n{}\n{}\n",
            coma(300.0 / n as f64, 2),
            coma(300.0 / total.max(1) as f64, 2),
            tabla_md(&rs),
            precision(&rs).0
        );
        md.push_str(&tabla_coludidos(&rs));
        if a.solo.is_none() {
            let (t, bien) = invisibilidad(a, if w > 2000 { 2 } else { 10 }, (w, h), hilos);
            md.push_str(&t);
            ok &= bien;
        }
        escribir(&format!("bench-{VERSION}-{w}x{h}.csv"), &tabla_csv(&rs));
    }
    escribir(&format!("bench-{VERSION}-tamanos.md"), &md);
    println!("{md}");
    ok
}

/// Filas de H5. Cada una trae su tamaño.
fn pantalla(a: &Args, hilos: usize) -> bool {
    let todas = filas::filas_h5();
    let ataques = filas::ataques_h5();
    let n = a.pruebas.unwrap_or(if a.rapido { 75 } else { 10_000 });
    let elegidas: Vec<&Fila> = todas
        .iter()
        .filter(|f| a.solo.as_ref().is_none_or(|s| f.id.starts_with(s)))
        .filter(|f| !(a.rapido && H5_CUBIERTAS.contains(&f.id.as_str())))
        .enumerate()
        .filter(|(i, _)| a.le_toca(*i))
        .map(|x| x.1)
        .collect();
    let rs = correr(a, &elegidas, n, (LADO, LADO), hilos, &ataques);
    let mut ok = rs.iter().all(|r| r.cumple);
    let mut md = format!(
        "# Benchmark {VERSION}, pantalla y mensajería\n\nSemilla {}, {n} pruebas por fila a ciegas y hasta {H5_INFORMADAS} con el original, {COMPRADORES} compradores. Umbral de {} σ en modo ciego y {} σ en modo informado.\n\n{}\n",
        a.semilla,
        coma(imagen::umbral_ciego(1, 1), 2),
        coma(imagen::umbral(1), 2),
        tabla_md(&rs)
    );
    md.push_str("Error de esquina de la geometría ciega sobre el lado corto, con los fallos incluidos.\n\n| Ataque | Parámetro | Mediana | p99 | Bajo 1 % |\n|---|---|---|---|---|\n");
    for r in (rs.iter()).filter(|r| r.modo == Modo::Ciego && !r.fila.sin_culpable()) {
        let mut v = r.esquinas.clone();
        v.sort_by(f64::total_cmp);
        let bien = v.iter().filter(|e| **e < META_ESQUINA).count();
        let p = |q: usize| coma(100.0 * v[(v.len() * q).div_ceil(100).max(1) - 1], 2);
        let _ = writeln!(
            md,
            "| {} | {} | {} % | {} % | {} % |",
            r.fila.ataque,
            r.fila.parametro,
            p(50),
            p(99),
            coma(pct(bien, v.len()), 2)
        );
        if r.fila.id.starts_with("pantalla") {
            ok &= a.rapido || bien as f64 >= 0.99 * v.len() as f64;
        }
    }
    let _ = writeln!(md, "\n{}", umbrales(&rs, a.calibracion));
    let sufijo = a.sufijo();
    escribir(
        &format!("bench-{VERSION}-pantalla{sufijo}.csv"),
        &tabla_csv(&rs),
    );
    escribir(&format!("bench-{VERSION}-pantalla{sufijo}.md"), &md);
    println!("{md}");
    ok
}

fn principal(a: &Args, todas: &[Fila], ataques: &[Ataque], hilos: usize) -> bool {
    let n = a
        .pruebas
        .unwrap_or(if a.rapido { PRUEBAS_RAPIDAS } else { 10_000 });
    let elegidas: Vec<&Fila> = todas
        .iter()
        .filter(|f| a.solo.as_ref().is_none_or(|s| f.id.starts_with(s)))
        .filter(|f| !(a.rapido && CUBIERTAS_POR_OTRA.contains(&f.id.as_str())))
        .enumerate()
        .filter(|(i, _)| a.le_toca(*i))
        .map(|x| x.1)
        .collect();
    eprintln!(
        "traze-bench {VERSION}: semilla {}, {n} pruebas por fila, {} filas, {hilos} hilos",
        a.semilla,
        elegidas.len()
    );
    let rs = correr(a, &elegidas, n, (LADO, LADO), hilos, ataques);
    let (texto_error, preciso) = precision(&rs);
    let mut ok = preciso && rs.iter().all(|r| r.cumple);
    let mut md = format!(
        "# Benchmark {VERSION}\n\nSemilla {}, {n} pruebas por fila{}, imágenes de {LADO}x{LADO}, {COMPRADORES} compradores. Umbral de {} σ en modo ciego con un candidato, {} σ con 100 y {} σ en modo informado.\n\n{}\n{texto_error}\n",
        a.semilla,
        if a.rapido { " (rápida)" } else { "" },
        coma(imagen::umbral_ciego(1, 1), 2),
        coma(imagen::umbral_ciego(1, 100), 2),
        coma(imagen::umbral(1), 2),
        tabla_md(&rs)
    );
    md.push_str(&tabla_coludidos(&rs));
    let _ = writeln!(md, "{}", umbrales(&rs, a.calibracion));
    let sufijo = a.sufijo();
    if a.con_comunes() {
        let casos = if a.rapido {
            n.min(INOCENTES_RAPIDOS)
        } else {
            n
        };
        let (t, bien) = invisibilidad(a, if a.rapido { 20 } else { 100 }, (LADO, LADO), hilos);
        let _ = writeln!(md, "{t}");
        let _ = writeln!(md, "{}", inocentes(a, todas, casos, hilos));
        let v = velocidad::medir_12mp(a.semilla, a.rapido);
        md.push_str(&texto_velocidad(&v));
        let ciega = v.deteccion.iter().filter(|d| !d.0.starts_with("limpio"));
        ok &= bien && v.embebido_ms < META_MS_12MP;
        ok &= ciega.map(|d| d.1).fold(0.0, f64::max) < META_MS_CIEGO_12MP;
    }
    escribir(&format!("bench-{VERSION}{sufijo}.csv"), &tabla_csv(&rs));
    escribir(&format!("bench-{VERSION}{sufijo}.md"), &md);
    println!("{md}");
    ok
}

/// Clips de la tabla de video: un dieciseisavo del área de 1080p.
const LADOS_VIDEO: (usize, usize) = (480, 270);
/// Pruebas por fila de video: a ciegas, con el original y sin culpable (las dos últimas en los dos modos).
/// Con 3.000 sin falsas, la tasa queda bajo 0,1 % con 95 % de confianza.
const PRUEBAS_VIDEO: [usize; 3] = [10_000, 3_000, 3_000];
/// Las mínimas para que una fila sin fallos demuestre 95 % son 73.
const PRUEBAS_VIDEO_RAPIDAS: [usize; 3] = [100, 75, 10];
/// Grupo pequeño en 1080p de verdad.
const PRUEBAS_1080: [usize; 3] = [80, 80, 40];
const FILAS_1080: [&str; 8] = [
    "v-ninguno",
    "v-jpeg-50",
    "v-duracion",
    "v-recorte-escala",
    "v-todo",
    "v-mezcla-promedio-3",
    "v-limpio",
    "v-contenido",
];
/// Filas de video que la corrida rápida salta: otra más dura cubre lo mismo.
const VIDEO_CUBIERTAS: [&str; 6] = [
    "v-perdidos-10",
    "v-rafaga",
    "v-ritmo-08",
    "v-jpeg-75",
    "v-mezcla-promedio-2",
    "v-mezcla-tramos-2",
];
const META_CPS_1080: f64 = 30.0;
/// Cambio medio de amplitud entre cuadros vecinos, en % (E7-T006).
const META_PARPADEO: f64 = 10.0;

fn texto_velocidad_video(v: &video::Velocidad, hilos: usize) -> String {
    let d = v.deteccion;
    format!(
        "Marcar 1080p, cuadros por segundo, clip de 3 s en memoria, medianas.\n\n| Paso | Cuadros por segundo |\n|---|---|\n| Marcar el plano Y, un núcleo | {} |\n| Leer Y4M, marcar y escribir, un núcleo | {} |\n| Leer Y4M, marcar y escribir, {hilos} hilos | {} |\n| SHA-256 del clip, que `embed` calcula antes | {} |\n\n| Detección en 1080p, un núcleo | Ciega | Con el original |\n|---|---|---|\n| Clip marcado de 3 s | {} s | {} s |\n| Clip limpio de 3 s (busca todo) | {} s | {} s |\n",
        coma(v.marcar, 0),
        coma(v.completo[0], 0),
        coma(v.completo[1], 0),
        coma(v.resumen, 0),
        coma(d[0][0], 2),
        coma(d[0][1], 2),
        coma(d[1][0], 2),
        coma(d[1][1], 2)
    )
}

/// PSNR, SSIM y parpadeo de los clips marcados. Devuelve el texto y si cumple.
fn calidad_video(a: &Args, n: usize, lados: (usize, usize), hilos: usize) -> (String, bool) {
    let v = en_paralelo(n, hilos, |i| video::calidad(a.semilla, i as u64, lados));
    let todos = |f: fn(&video::Calidad) -> &Vec<f64>| -> (f64, f64) {
        let x: Vec<f64> = v.iter().flat_map(|c| f(c).iter().copied()).collect();
        let media = x.iter().sum::<f64>() / x.len() as f64;
        (media, x.iter().copied().fold(f64::INFINITY, f64::min))
    };
    let (p, s) = (todos(|c| &c.psnr), todos(|c| &c.ssim));
    let mut t = format!(
        "Invisibilidad por cuadro en {n} clips: PSNR medio {} dB (mínimo {}), SSIM medio {} (mínimo {}).\n\n| Parpadeo entre cuadros vecinos | Cambio medio de amplitud por bloque | Bloques que cambian más de 10 % | Cambio de la huella | Aumento de la diferencia entre cuadros |\n|---|---|---|---|---|\n",
        coma(p.0, 2),
        coma(p.1, 2),
        coma(s.0, 4),
        coma(s.1, 4)
    );
    let mut ok = p.0 >= 40.0 && s.0 >= 0.98;
    for (k, que) in ["Cámara fija", "Cámara en movimiento"].iter().enumerate() {
        let q = v
            .iter()
            .fold(video::Parpadeo::default(), |s, c| s.juntar(&c.parpadeo[k]));
        let _ = writeln!(
            t,
            "| {que} | {} % | {} % | {} % | {} % |",
            coma(q.cambio(), 2),
            coma(q.grandes(), 2),
            coma(q.salto(), 1),
            coma(q.exceso(), 2)
        );
        ok &= q.cambio() < META_PARPADEO;
    }
    (t, ok)
}

/// Cola del puntaje acumulado de pocos clips con muchas llaves.
fn cola_video(
    a: &Args,
    clips: usize,
    llaves: usize,
    lados: (usize, usize),
    hilos: usize,
) -> String {
    let mut t = format!(
        "Puntaje acumulado de 20 cuadros con {llaves} llaves al azar por clip y 1.024 compradores inocentes por llave. \"Como si fueran independientes\" suma un puntaje por cuadro y divide por la raíz de 20.\n\n| Clip | Puntajes | Media | Varianza | Sobre 3 σ | Sobre 4 σ | Sobre 4,75 σ | Máximo | Máximo con cota | Varianza como si fueran independientes | Su máximo |\n|---|---|---|---|---|---|---|---|---|---|---|\n| gaussiana ideal | - | 0 | 1 | 1,3e-3 | 3,2e-5 | 1,0e-6 | - | - | 1 | - |\n"
    );
    for (marcado, que) in [(false, "limpios"), (true, "marcados con otra llave")] {
        let sumas = en_paralelo(clips, hilos, |i| {
            video::sumas_de_un_clip(a.semilla, i as u64, lados, marcado)
        });
        let v = en_paralelo(clips * llaves, hilos, |i| {
            video::cola(&sumas[i % clips], a.semilla, i as u64)
        });
        // La varianza de cada clip por separado: si uno solo la inflara, el promedio lo taparía.
        let peor = (0..clips)
            .map(|k| {
                let c = (v.iter().skip(k).step_by(clips))
                    .fold(video::Cola::default(), |s, c| s.juntar(c));
                c.cuadrados / c.n
            })
            .fold(0.0, f64::max);
        let c = v.iter().fold(video::Cola::default(), |s, c| s.juntar(c));
        let e = |v: f64| format!("{:.1e}", v / c.n).replace('.', ",");
        let _ = writeln!(
            t,
            "| {clips} {que} | {:.0} | {} | {} (peor clip {}) | {} | {} | {} | {} | {} | {} | {} |",
            c.n,
            coma(c.suma / c.n, 4),
            coma(c.cuadrados / c.n, 3),
            coma(peor, 3),
            e(c.sobre[0]),
            e(c.sobre[1]),
            e(c.sobre[2]),
            coma(c.maximo, 2),
            coma(c.maximo_cota, 2),
            coma(c.ingenuo / c.n, 2),
            coma(c.maximo_ingenuo, 1)
        );
    }
    t
}

fn correr_video<'a>(
    a: &Args,
    todas: &'a [video::FilaVideo],
    filas: &[&'a video::FilaVideo],
    pruebas: [usize; 3],
    lados: (usize, usize),
    hilos: usize,
) -> (Vec<Resultado<'a>>, String) {
    let mut rs = Vec::new();
    let mut sinc = String::from("| Ataque | Parámetro | Cuadros emparejados | Con el suyo | Acusado sin recurrir al modo ciego |\n|---|---|---|---|---|\n");
    for (f, modo) in filas.iter().flat_map(|f| MODOS.map(|m| (*f, m))) {
        let n = match (f.fila.sin_culpable(), modo) {
            (_, Modo::Informado) if pruebas[1] == 0 => continue,
            (true, _) => pruebas[2],
            (_, Modo::Informado) => pruebas[1],
            _ => pruebas[0],
        };
        let correr = |n| {
            let t0 = Instant::now();
            let v = en_paralelo(n, hilos, |i| {
                video::una_prueba(f, modo, a.semilla, i as u64, lados, todas)
            });
            let p: Vec<Prueba> = v.iter().map(|v| v.prueba).collect();
            (resumir(a, &f.fila, modo, &p, t0), v)
        };
        let (mut r, mut v) = correr(n);
        if a.rapido && !f.fila.sin_culpable() && indecisa(r.aciertos, r.falsas, n, f.fila.meta()) {
            (r, v) = correr(4 * n);
        }
        if modo == Modo::Informado && f.fila.caso != filas::Caso::OriginalEquivocado {
            let (c, t) = (v.iter()).fold((0, 0), |s, v| (s.0 + v.correctas, s.1 + v.parejas));
            let directas = v.iter().filter(|v| v.por_residuo).count();
            let _ = writeln!(
                sinc,
                "| {} | {} | {t} | {} % | {} |",
                f.fila.ataque,
                f.fila.parametro,
                coma(pct(c, t.max(1)), 2),
                if f.fila.sin_culpable() {
                    "-".into()
                } else {
                    coma(pct(directas, v.len()), 2) + " %"
                }
            );
        }
        rs.push(r);
    }
    (rs, sinc)
}

/// Peor inocente de cada modo contra su umbral.
fn inocentes_video(rs: &[Resultado]) -> String {
    let mut t = String::from("| Modo | Detecciones sin culpable | Peor inocente | Detecciones con culpable | Peor inocente | Umbral |\n|---|---|---|---|---|---|\n");
    for modo in MODOS {
        let de = |sin: bool| -> (usize, f64) {
            let v = (rs.iter()).filter(|r| r.modo == modo && r.fila.sin_culpable() == sin);
            v.flat_map(|r| &r.inocentes)
                .fold((0, 0.0), |s, u| (s.0 + 1, f64::max(s.1, *u)))
        };
        let (s, c) = (de(true), de(false));
        let u = if modo == Modo::Ciego {
            traze_core::video::ciego::umbral(1, 1)
        } else {
            traze_core::video::informado::umbral(1)
        };
        let _ = writeln!(
            t,
            "| {} | {} | {} σ | {} | {} σ | {} σ |",
            nombre(modo),
            s.0,
            coma(s.1, 2),
            c.0,
            coma(c.1, 2),
            coma(u, 2)
        );
    }
    t
}

fn limites_video(a: &Args, hilos: usize) -> bool {
    let todas = video::limites();
    let filas: Vec<_> = todas.iter().collect();
    let pruebas = [a.pruebas.unwrap_or(400); 3];
    let (rs, sinc) = correr_video(a, &todas, &filas, pruebas, LADOS_VIDEO, hilos);
    let md = format!("{}\n{}\n{sinc}", tabla_md(&rs), tabla_coludidos(&rs));
    escribir(&format!("bench-video-{VERSION_VIDEO}-limites.md"), &md);
    println!("{md}");
    rs.iter().all(|r| r.falsas == 0)
}

/// Pruebas por fila tras AV1: con culpable y sin culpable, en cada modo.
#[cfg(feature = "av1")]
const PRUEBAS_AV1: [usize; 3] = [1000, 300, 1000];
/// En la corrida rápida, para que la CI baje de 10 minutos. Son 75 porque con menos la fila no decide y se repite
/// entera con más pruebas.
#[cfg(feature = "av1")]
const PRUEBAS_AV1_RAPIDAS: [usize; 3] = [75, 75, 10];

/// Filas tras AV1. Codificar manda en el tiempo, así que la muestra es menor y la tabla dice qué alcanza a
/// afirmar.
#[cfg(feature = "av1")]
fn av1(a: &Args, hilos: usize) -> bool {
    let todas = video::filas_av1();
    let filas: Vec<_> = (todas.iter())
        .filter(|f| a.solo.as_ref().is_none_or(|s| f.fila.id.starts_with(s)))
        .collect();
    let base = if a.rapido {
        PRUEBAS_AV1_RAPIDAS
    } else {
        PRUEBAS_AV1
    };
    let pruebas = a.pruebas.map_or(base, |n| [n; 3]);
    let (w, h) = LADOS_VIDEO;
    let (rs, sinc) = correr_video(a, &todas, &filas, pruebas, (w, h), hilos);
    let mut md = format!(
        "# Benchmark {VERSION_VIDEO}, AV1\n\nSemilla {}. Clips de 3 s a 30 cuadros por segundo en {w}x{h}. rav1e 0.7 con cuantizador constante y velocidad 10, sobre los tres canales. Pruebas por fila: {} a ciegas, {} con el original y {} sin culpable. Con 0 falsas en {} pruebas, la tasa real está bajo {} % con 95 % de confianza.\n\n{}\n{}\n{sinc}\n",
        a.semilla,
        pruebas[0],
        pruebas[1],
        pruebas[2],
        pruebas[2],
        coma(300.0 / pruebas[2] as f64, 2),
        tabla_md(&rs),
        inocentes_video(&rs)
    );
    md.push_str("| Cuantizador | Kilobits por segundo, mediana | PSNR del códec en Y, mediana |\n|---|---|---|\n");
    // Solo informa, no decide ninguna meta.
    let clips = if a.rapido { 6 } else { 24 };
    for (q, kbps, psnr) in video::tasas_av1(a.semilla, clips, (w, h), hilos) {
        let _ = writeln!(md, "| {q} | {} | {} dB |", coma(kbps, 0), coma(psnr, 1));
    }
    escribir(&format!("bench-{VERSION_VIDEO}-av1.csv"), &tabla_csv(&rs));
    escribir(&format!("bench-{VERSION_VIDEO}-av1.md"), &md);
    println!("{md}");
    rs.iter().all(|r| {
        r.falsas == 0
            && (r.fila.sin_culpable() || pct(r.aciertos, r.pruebas) >= 100.0 * r.fila.meta())
    })
}

/// Pruebas por fila tras el códec propio: a ciegas, con el original y sin culpable.
const PRUEBAS_CODEC: [usize; 3] = [1000, 300, 1000];
/// En la corrida rápida solo va el modo ciego, para que la CI baje de 10 minutos. Con 75 aciertos de 75 el intervalo
/// ya queda sobre la meta.
const PRUEBAS_CODEC_RAPIDAS: [usize; 3] = [75, 0, 10];

/// Corre las filas de video tras el códec propio.
fn correr_codec<'a>(
    a: &Args,
    todas: &'a [video::FilaVideo],
    hilos: usize,
) -> (Vec<Resultado<'a>>, String, [usize; 3]) {
    let filas: Vec<_> = (todas.iter())
        .filter(|f| a.solo.as_ref().is_none_or(|s| f.fila.id.starts_with(s)))
        .enumerate()
        .filter(|(i, _)| a.le_toca(*i))
        .map(|x| x.1)
        .collect();
    let base = if a.rapido {
        PRUEBAS_CODEC_RAPIDAS
    } else {
        PRUEBAS_CODEC
    };
    let pruebas = a.pruebas.map_or(base, |n| [n; 3]);
    let (rs, sinc) = correr_video(a, todas, &filas, pruebas, LADOS_VIDEO, hilos);
    (rs, sinc, pruebas)
}

/// Filas tras el códec propio.
fn codec(a: &Args, hilos: usize) -> bool {
    let todas = video::filas_codec();
    let (rs, sinc, pruebas) = correr_codec(a, &todas, hilos);
    let (w, h) = LADOS_VIDEO;
    let md = format!(
        "# Benchmark {VERSION_VIDEO}, códec propio\n\nSemilla {}. Clips de {w}x{h}, {} cuadros a 30 por segundo. Pruebas por fila: {} a ciegas, {} con el original y {} sin culpable.\n\n{}\n{}\n{sinc}\n",
        a.semilla,
        video::CUADROS,
        pruebas[0],
        pruebas[1],
        pruebas[2],
        tabla_md(&rs),
        inocentes_video(&rs)
    );
    escribir(&format!("bench-{VERSION_VIDEO}-codec.csv"), &tabla_csv(&rs));
    escribir(&format!("bench-{VERSION_VIDEO}-codec.md"), &md);
    println!("{md}");
    rs.iter().all(|r| r.cumple)
}

/// Pruebas por fila de las filas de imagen de H6.
const PRUEBAS_INTEGRACION: usize = 10_000;
const PRUEBAS_INTEGRACION_RAPIDAS: usize = 100;

/// Todas las filas de H6. La detección por HTTP contra la CLI no es una fila: la cubre byte a byte la prueba
/// `crates/cli/tests/servicio.rs`.
fn integracion(a: &Args, hilos: usize) -> bool {
    let video = video::filas_codec();
    let (mut rs, _, _) = correr_codec(a, &video, hilos);
    let imagen = integracion::filas();
    let elegidas = (imagen.iter())
        .filter(|f| a.solo.as_ref().is_none_or(|s| f.fila.id.starts_with(s)))
        .enumerate()
        .filter(|(i, _)| a.le_toca(*i))
        .map(|x| x.1);
    for (f, modo) in elegidas.flat_map(|f| MODOS.map(|m| (f, m))) {
        let grande = f.lados == filas::LADOS_REALES;
        let n = a.pruebas.unwrap_or(match (a.rapido, modo) {
            (true, _) => PRUEBAS_INTEGRACION_RAPIDAS,
            (false, Modo::Informado) if grande => H5_INFORMADAS,
            (false, _) => PRUEBAS_INTEGRACION,
        });
        let correr = |n| {
            let t0 = Instant::now();
            let p = en_paralelo(n, hilos, |i| {
                integracion::una_prueba(f, modo, a.semilla, i as u64)
            });
            resumir(a, &f.fila, modo, &p, t0)
        };
        let mut r = correr(n);
        let ampliar = a.rapido && a.pruebas.is_none() && !f.fila.sin_culpable();
        if ampliar && indecisa(r.aciertos, r.falsas, n, f.fila.meta()) {
            r = correr(4 * n);
        }
        rs.push(r);
    }
    let md = format!(
        "# Benchmark {VERSION_INTEGRACION}, integración\n\nSemilla {}{}. La columna de pruebas de cada fila está en el CSV.\n\n{}\n{}\nDetección por HTTP igual a la CLI: la cubre byte a byte `crates/cli/tests/servicio.rs`.\n",
        a.semilla,
        if a.rapido { " (rápida)" } else { "" },
        tabla_md(&rs),
        inocentes_video(&rs)
    );
    let sufijo = a.sufijo();
    let nombre = format!("bench-{VERSION_INTEGRACION}-integracion{sufijo}");
    escribir(&format!("{nombre}.csv"), &tabla_csv(&rs));
    escribir(&format!("{nombre}.md"), &md);
    println!("{md}");
    rs.iter().all(|r| r.cumple)
}

fn principal_video(a: &Args, hilos: usize) -> bool {
    if a.limites {
        return limites_video(a, hilos);
    }
    let todas = video::filas();
    let elegidas: Vec<_> = (todas.iter())
        .filter(|f| (a.solo.as_ref()).is_none_or(|s| f.fila.id.starts_with(s)))
        .filter(|f| !(a.rapido && VIDEO_CUBIERTAS.contains(&f.fila.id.as_str())))
        .enumerate()
        .filter(|(i, _)| a.le_toca(*i))
        .map(|x| x.1)
        .collect();
    let base = if a.rapido {
        PRUEBAS_VIDEO_RAPIDAS
    } else {
        PRUEBAS_VIDEO
    };
    let pruebas = a.pruebas.map_or(base, |n| [n; 3]);
    let (w, h) = LADOS_VIDEO;
    let (rs, sinc) = correr_video(a, &todas, &elegidas, pruebas, (w, h), hilos);
    let mut ok = rs.iter().all(|r| r.cumple);
    let mut md = format!(
        "# Benchmark de video {VERSION_VIDEO}\n\nSemilla {}. Clips de {w}x{h}, {} cuadros a 30 por segundo, 3 cortes, {COMPRADORES} compradores. Pruebas por fila: {} a ciegas, {} con el original y {} sin culpable.\n\n{}\n{}\nSincronía contra el original, con un cuadro de margen.\n\n{sinc}\n{}\n",
        a.semilla,
        video::CUADROS,
        pruebas[0],
        pruebas[1],
        pruebas[2],
        tabla_md(&rs),
        tabla_coludidos(&rs),
        inocentes_video(&rs)
    );
    let sufijo = a.sufijo();
    escribir(
        &format!("bench-video-{VERSION_VIDEO}{sufijo}.csv"),
        &tabla_csv(&rs),
    );
    if a.con_comunes() {
        let (t, bien) = calidad_video(a, if a.rapido { 20 } else { 200 }, (w, h), hilos);
        let _ = writeln!(md, "{t}");
        ok &= bien;
        let (clips, llaves) = if a.rapido { (4, 200) } else { (30, 10_000) };
        let _ = writeln!(md, "{}", cola_video(a, clips, llaves, (w, h), hilos));
        let v = video::velocidad(a.semilla, hilos);
        md.push_str(&texto_velocidad_video(&v, hilos));
        ok &= v.marcar >= META_CPS_1080 && v.completo[0] >= META_CPS_1080;
    }
    if !a.rapido && a.con_comunes() {
        let f: Vec<_> = (todas.iter())
            .filter(|f| FILAS_1080.contains(&f.fila.id.as_str()))
            .collect();
        let pruebas = a.pruebas.map_or(PRUEBAS_1080, |n| [n; 3]);
        let (rs, sinc) = correr_video(a, &todas, &f, pruebas, (1920, 1080), hilos.min(12));
        ok &= rs
            .iter()
            .all(|r| r.falsas == 0 && (r.fila.sin_culpable() || r.ic.1 >= r.fila.meta()));
        let _ = write!(
            md,
            "\n## 1920x1080\n\n{} pruebas por fila y {} sin culpable. No alcanzan para afirmar 0,1 % de falsas.\n\n{}\n{}\n{sinc}\n{}\n",
            pruebas[0],
            pruebas[2],
            tabla_md(&rs),
            tabla_coludidos(&rs),
            inocentes_video(&rs)
        );
        escribir(
            &format!("bench-video-{VERSION_VIDEO}-1920x1080.csv"),
            &tabla_csv(&rs),
        );
    }
    escribir(&format!("bench-video-{VERSION_VIDEO}{sufijo}.md"), &md);
    println!("{md}");
    ok
}

fn main() {
    let mut a = Args::parse();
    if a.calibracion {
        a.semilla = SEMILLA_CALIBRACION;
    }
    let hilos = a
        .hilos
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |v| v.get()));
    if a.velocidad && a.video {
        let v = video::velocidad(a.semilla, hilos);
        println!("{}", texto_velocidad_video(&v, hilos));
        return;
    }
    if a.velocidad {
        println!(
            "{}",
            texto_velocidad(&velocidad::medir_12mp(a.semilla, a.rapido))
        );
        return;
    }
    let todas = filas::filas();
    let ataques = filas::con_residuo(&todas);
    let t0 = Instant::now();
    #[cfg(feature = "av1")]
    if a.av1 {
        let ok = av1(&a, hilos);
        eprintln!("total: {:.0} s", t0.elapsed().as_secs_f64());
        std::process::exit((a.exigir_metas && !ok) as i32);
    }
    let ok = if a.integracion {
        integracion(&a, hilos)
    } else if a.codec {
        codec(&a, hilos)
    } else if a.video {
        principal_video(&a, hilos)
    } else if a.pantalla {
        pantalla(&a, hilos)
    } else if a.tamanos {
        tamanos(&a, &todas, &ataques, hilos)
    } else {
        principal(&a, &todas, &ataques, hilos)
    };
    eprintln!("total: {:.0} s", t0.elapsed().as_secs_f64());
    if a.exigir_metas && !ok {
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
    fn solo_se_amplia_lo_que_la_muestra_no_decide() {
        assert!(!indecisa(197, 0, 200, 0.95)); // ya cumple
        assert!(indecisa(196, 0, 200, 0.95));
        assert!(indecisa(190, 0, 200, 0.95));
        assert!(!indecisa(189, 0, 200, 0.95)); // bajo la meta
        assert!(!indecisa(196, 1, 200, 0.95)); // con una falsa
    }

    #[test]
    fn partes_validas() {
        assert_eq!(leer_parte("2/3"), Ok((2, 3)));
        for s in ["0/2", "3/2", "1", "a/b", "1/0"] {
            assert!(leer_parte(s).is_err(), "{s}");
        }
    }

    #[test]
    fn paralelo_igual_a_secuencial() {
        let f = |i: usize| i * i;
        assert_eq!(en_paralelo(100, 1, f), en_paralelo(100, 8, f));
    }

    #[test]
    fn semillas_de_calibracion_y_medicion_no_se_cruzan() {
        let mut vistas = std::collections::HashSet::new();
        for base in [SEMILLA_BASE, SEMILLA_CALIBRACION] {
            let video = video::filas().into_iter().map(|f| f.fila);
            for f in (filas::filas().into_iter())
                .chain(filas::filas_h5())
                .chain(video)
            {
                for i in 0..10_000 {
                    assert!(vistas.insert(semilla_prueba(base, &f.id, i)));
                }
            }
        }
    }
}
