#![allow(dead_code)]
//! CLI delgada sobre traze-core. Las llaves se leen de un archivo fuera del repositorio o de una
//! variable de entorno, nunca de argumentos que queden en el historial.

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "traze",
    version,
    about = "Marca de agua por comprador y rastreo de filtraciones"
)]
struct Cli {
    #[command(subcommand)]
    orden: Orden,
}

#[derive(Subcommand)]
enum Orden {
    /// Marca una imagen o una secuencia para un comprador.
    Embed {
        entrada: std::path::PathBuf,
        salida: std::path::PathBuf,
        #[arg(long)]
        token: String,
        #[arg(long)]
        llave: std::path::PathBuf,
    },
    /// Detecta qué comprador corresponde a una copia sospechosa.
    Detect {
        sospechosa: std::path::PathBuf,
        #[arg(long)]
        original: Option<std::path::PathBuf>,
        #[arg(long)]
        llave: std::path::PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();
    match cli.orden {
        Orden::Embed { .. } | Orden::Detect { .. } => {
            eprintln!("aún no implementado (E5)");
            std::process::exit(2);
        }
    }
}
