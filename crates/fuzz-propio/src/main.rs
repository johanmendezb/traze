//! `cargo run --release -p traze-fuzz -- [--entradas 1000000] [--semilla 1]`

use clap::Parser;
use traze_fuzz::{correr, y4m};

#[derive(Parser)]
struct Args {
    #[arg(long, default_value_t = 1_000_000)]
    entradas: u64,
    #[arg(long, default_value_t = 20_261_213)]
    semilla: u64,
}

fn main() {
    let a = Args::parse();
    let hilos = std::thread::available_parallelism().map_or(1, |v| v.get());
    let t = std::time::Instant::now();
    match correr(
        a.semilla,
        a.entradas,
        hilos,
        &y4m::semillas(),
        y4m::TROZOS,
        y4m::objetivo,
    ) {
        Ok(n) => println!(
            "y4m: {} entradas mutadas sin fallos ({n} aceptadas) en {:.1} s",
            a.entradas,
            t.elapsed().as_secs_f64()
        ),
        Err(f) => {
            eprintln!(
                "y4m: falla la entrada {} con semilla {}: {}\n{:?}",
                f.entrada,
                a.semilla,
                f.motivo,
                String::from_utf8_lossy(&f.bytes)
            );
            std::process::exit(1);
        }
    }
}
