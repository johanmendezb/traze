//! CLI delgada sobre traze-core. Las llaves se leen de un archivo fuera del repositorio o de una
//! variable de entorno, nunca de argumentos que queden en el historial.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use traze_core::{
    capas,
    entrada::{decodificar, Limites},
    imagen, IdContenido, LlaveCliente, Modo, TokenComprador,
};

/// Variable de entorno con la ruta del archivo de llave, si no se pasa `--llave`.
const VARIABLE_LLAVE: &str = "TRAZE_LLAVE_ARCHIVO";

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
        /// Token opaco del comprador (su índice entre 0 y 1023).
        #[arg(long)]
        token: String,
        /// Archivo con la llave del cliente, `[ID:]` y 64 caracteres hexadecimales. Si falta, se usa
        /// la ruta de TRAZE_LLAVE_ARCHIVO.
        #[arg(long)]
        llave: Option<PathBuf>,
    },
    /// Detecta qué comprador corresponde a una copia sospechosa.
    Detect {
        sospechosa: PathBuf,
        /// El mismo archivo original que se marcó, byte a byte (modo informado).
        #[arg(long)]
        original: Option<PathBuf>,
        /// Sin el original (modo ciego): identificador de contenido que imprimió `embed`. Se repite
        /// para probar varios archivos candidatos.
        #[arg(long, conflicts_with = "original")]
        contenido: Vec<String>,
        /// Archivo de llave. Se repite para probar también llaves anteriores. Si falta, se usa la
        /// ruta de TRAZE_LLAVE_ARCHIVO.
        #[arg(long)]
        llave: Vec<PathBuf>,
    },
}

fn ruta_del_entorno() -> Result<PathBuf, String> {
    std::env::var_os(VARIABLE_LLAVE)
        .map(PathBuf::from)
        .ok_or_else(|| format!("falta --llave o la variable {VARIABLE_LLAVE}"))
}

fn leer_llave(ruta: &Path) -> Result<LlaveCliente, String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let modo = std::fs::metadata(ruta)
            .map_err(|e| format!("no se pudo leer la llave: {e}"))?
            .permissions()
            .mode();
        if modo & 0o077 != 0 {
            return Err(format!(
                "otros usuarios pueden abrir la llave (permisos {:o}). Corre: chmod 600 {}",
                modo & 0o777,
                ruta.display()
            ));
        }
    }
    let texto =
        std::fs::read_to_string(ruta).map_err(|e| format!("no se pudo leer la llave: {e}"))?;
    LlaveCliente::desde_texto(&texto).map_err(|e| e.to_string())
}

/// Lee y decodifica dentro de los límites de DEC-024. Devuelve también el identificador del
/// contenido, que sale de los bytes del archivo.
fn abrir(ruta: &Path) -> Result<(image::DynamicImage, IdContenido), String> {
    let limites = Limites::default();
    let mal = |e: String| format!("no se pudo abrir {}: {e}", ruta.display());
    let peso = std::fs::metadata(ruta)
        .map_err(|e| mal(e.to_string()))?
        .len();
    limites
        .comprobar_bytes(peso)
        .map_err(|e| mal(e.to_string()))?;
    let bytes = std::fs::read(ruta).map_err(|e| mal(e.to_string()))?;
    let img = decodificar(&bytes, &limites).map_err(|e| mal(e.to_string()))?;
    Ok((img, IdContenido::de_bytes(&bytes)))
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
            let llave = leer_llave(&llave.map_or_else(ruta_del_entorno, Ok)?)?;
            let (img, contenido) = abrir(&entrada)?;
            let pedido = capas::PedidoMarca {
                token: TokenComprador(token),
                contenido,
                texto_visible: None,
                con_metadatos: false,
            };
            let marcada = capas::marcar_imagen(&img, &pedido, &llave).map_err(|e| e.to_string())?;
            guardar(&marcada, &salida)?;
            println!("marcada: {}", salida.display());
            println!("contenido: {}", contenido.a_hex());
            Ok(())
        }
        Orden::Detect {
            sospechosa,
            original,
            contenido,
            llave,
        } => {
            let rutas = if llave.is_empty() {
                vec![ruta_del_entorno()?]
            } else {
                llave
            };
            let llaves = rutas
                .iter()
                .map(|r| leer_llave(r))
                .collect::<Result<Vec<_>, _>>()?;
            let (s, _) = abrir(&sospechosa)?;
            let (o, contenidos, modo) = match original {
                Some(r) => {
                    let (o, c) = abrir(&r)?;
                    (Some(o), vec![c], Modo::Informado)
                }
                None if contenido.is_empty() => {
                    return Err("falta --original o al menos un --contenido".into())
                }
                None => {
                    let c = contenido.iter().map(|c| IdContenido::desde_hex(c));
                    let c = c.collect::<Result<Vec<_>, _>>();
                    (None, c.map_err(|e| e.to_string())?, Modo::Ciego)
                }
            };
            let d = imagen::detectar(&s, o.as_ref(), modo, &contenidos, &llaves)
                .map_err(|e| e.to_string())?;
            if d.mezcla_ambigua {
                println!("mezcla de tres o más copias de un formato anterior: no se acusa a nadie porque podría señalar a un inocente");
                return Ok(());
            }
            let Some(primero) = d.acusados.first() else {
                println!(
                    "sin marca (puntaje máximo {:.1} sigma, umbral {:.1})",
                    d.puntaje_maximo, d.umbral
                );
                return Ok(());
            };
            if d.acusados.len() > 1 {
                println!("mezcla de copias de {} compradores", d.acusados.len());
            }
            for a in &d.acusados {
                println!(
                    "comprador: {} (puntaje {:.1} sigma, umbral {:.1}, probabilidad de acusar por error menor que {:.0e}, llave {}, versión {})",
                    a.token.0,
                    a.puntaje_sigma,
                    d.umbral,
                    a.prob_falsa,
                    a.id_llave.0,
                    a.version.numero()
                );
            }
            println!("contenido: {}", primero.contenido.a_hex());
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
