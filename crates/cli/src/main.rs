//! CLI delgada sobre traze-core. Las llaves se leen de un archivo fuera del repositorio o de una
//! variable de entorno, nunca de argumentos que queden en el historial.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use traze_core::{capas, imagen, LlaveCliente, Modo, TokenComprador};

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
    /// Marca una imagen para un comprador.
    Embed {
        entrada: PathBuf,
        salida: PathBuf,
        /// Token opaco del comprador (en H1, su índice entre 0 y 1023).
        #[arg(long)]
        token: String,
        /// Archivo con la llave del cliente: 64 caracteres hexadecimales.
        #[arg(long)]
        llave: PathBuf,
    },
    /// Detecta qué comprador corresponde a una copia sospechosa.
    Detect {
        sospechosa: PathBuf,
        /// Original sin marca (modo informado). En H1 es obligatorio.
        #[arg(long)]
        original: Option<PathBuf>,
        #[arg(long)]
        llave: PathBuf,
    },
}

fn leer_llave(ruta: &Path) -> Result<LlaveCliente, String> {
    let texto =
        std::fs::read_to_string(ruta).map_err(|e| format!("no se pudo leer la llave: {e}"))?;
    LlaveCliente::desde_hex(&texto).map_err(|e| e.to_string())
}

fn abrir(ruta: &Path) -> Result<image::DynamicImage, String> {
    image::open(ruta).map_err(|e| format!("no se pudo abrir {}: {e}", ruta.display()))
}

fn guardar(img: &image::DynamicImage, ruta: &Path) -> Result<(), String> {
    let ext = ruta
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let r = if ext == "jpg" || ext == "jpeg" {
        // Calidad alta: la copia entregada no debería gastar margen de la huella.
        std::fs::File::create(ruta)
            .map_err(image::ImageError::IoError)
            .and_then(|f| {
                image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(f), 95)
                    .encode_image(&img.to_rgb8())
            })
    } else {
        img.save(ruta)
    };
    r.map_err(|e| format!("no se pudo guardar {}: {e}", ruta.display()))
}

fn correr(cli: Cli) -> Result<(), String> {
    match cli.orden {
        Orden::Embed {
            entrada,
            salida,
            token,
            llave,
        } => {
            let llave = leer_llave(&llave)?;
            let img = abrir(&entrada)?;
            let pedido = capas::PedidoMarca {
                token: TokenComprador(token),
                texto_visible: None,
                con_metadatos: false,
            };
            let marcada = capas::marcar_imagen(&img, &pedido, &llave).map_err(|e| e.to_string())?;
            guardar(&marcada, &salida)?;
            println!("marcada: {}", salida.display());
            Ok(())
        }
        Orden::Detect {
            sospechosa,
            original,
            llave,
        } => {
            let llave = leer_llave(&llave)?;
            let s = abrir(&sospechosa)?;
            let o = original.as_deref().map(abrir).transpose()?;
            let modo = if o.is_some() {
                Modo::Informado
            } else {
                Modo::Ciego
            };
            let d = imagen::detectar(&s, o.as_ref(), modo, &llave).map_err(|e| e.to_string())?;
            match d.acusados.first() {
                Some(a) => println!(
                    "comprador: {} (puntaje {:.1} sigma)",
                    a.token.0, a.puntaje_sigma
                ),
                None => println!(
                    "sin acusación (puntaje máximo {:.1} sigma, umbral {:.1})",
                    d.margen_sigma,
                    imagen::UMBRAL_SIGMA
                ),
            }
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    match correr(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("traze: {e}");
            ExitCode::from(2)
        }
    }
}
