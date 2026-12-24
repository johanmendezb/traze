//! CLI delgada sobre traze-core. Las llaves se leen de un archivo fuera del repositorio o de una
//! variable de entorno, nunca de argumentos que queden en el historial.

use std::io::{BufReader, BufWriter, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use traze_core::{
    capas,
    entrada::{decodificar, Limites},
    imagen,
    sha256::Sha256,
    video::{
        self,
        marcar::{en_orden, marcar_y4m},
        png::Secuencia,
        y4m::{Escritor, Indexado, Lector},
        Clip, Marcador,
    },
    Deteccion, IdContenido, LlaveCliente, Modo, TokenComprador,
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
    /// Marca una imagen, un video Y4M o una carpeta de cuadros PNG numerados para un comprador.
    Embed {
        entrada: PathBuf,
        /// Archivo de salida, o carpeta si la entrada es una carpeta.
        salida: PathBuf,
        /// Token opaco del comprador (su índice entre 0 y 1023).
        #[arg(long)]
        token: String,
        /// Archivo con la llave del cliente, `[ID:]` y 64 caracteres hexadecimales. Si falta, se usa
        /// la ruta de TRAZE_LLAVE_ARCHIVO.
        #[arg(long)]
        llave: Option<PathBuf>,
        /// Hilos para marcar video (por defecto, todos los núcleos).
        #[arg(long)]
        hilos: Option<usize>,
    },
    /// Detecta qué comprador corresponde a una copia sospechosa, de imagen o de video.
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

fn es_y4m(ruta: &Path) -> bool {
    (ruta.extension()).is_some_and(|e| e.eq_ignore_ascii_case("y4m"))
}

fn es_video(ruta: &Path) -> bool {
    ruta.is_dir() || es_y4m(ruta)
}

/// Identificador de un clip: resumen del archivo Y4M entero o de los PNG de la carpeta.
fn contenido_de_video(ruta: &Path) -> traze_core::Resultado<IdContenido> {
    if ruta.is_dir() {
        return Secuencia::abrir(ruta, Limites::default())?.contenido();
    }
    let mut f = std::fs::File::open(ruta)?;
    let (mut h, mut b) = (Sha256::default(), vec![0u8; 1 << 20]);
    loop {
        match f.read(&mut b)? {
            0 => return Ok(IdContenido(h.terminar())),
            n => h.agregar(&b[..n]),
        }
    }
}

fn abrir_clip(ruta: &Path) -> traze_core::Resultado<Box<dyn Clip>> {
    if ruta.is_dir() {
        return Ok(Box::new(Secuencia::abrir(ruta, Limites::default())?));
    }
    let f = BufReader::new(std::fs::File::open(ruta)?);
    Ok(Box::new(Indexado::nuevo(f, Limites::default())?))
}

/// Marca un clip en streaming. Devuelve el identificador de contenido y el número de cuadros.
fn marcar_video(
    entrada: &Path,
    salida: &Path,
    token: &TokenComprador,
    llave: &LlaveCliente,
    hilos: usize,
) -> Result<(IdContenido, usize), String> {
    let mal = |e: traze_core::Error| format!("no se pudo marcar {}: {e}", entrada.display());
    let id = capas::indice_de_token(token).map_err(|e| e.to_string())?;
    // Escribir sobre la entrada la destruiría antes de leerla.
    if let (Ok(a), Ok(b)) = (entrada.canonicalize(), salida.canonicalize()) {
        if a == b {
            return Err("la salida no puede ser la misma que la entrada".into());
        }
    }
    let contenido = contenido_de_video(entrada).map_err(mal)?;
    let m = Marcador::nuevo(id, llave, &contenido);
    let n = if entrada.is_dir() {
        marcar_carpeta(entrada, salida, &m, hilos)
    } else {
        marcar_archivo(entrada, salida, &m, hilos)
    };
    Ok((contenido, n.map_err(mal)?))
}

fn marcar_archivo(
    entrada: &Path,
    salida: &Path,
    m: &Marcador,
    hilos: usize,
) -> traze_core::Resultado<usize> {
    let e = BufReader::with_capacity(1 << 20, std::fs::File::open(entrada)?);
    let mut l = Lector::nuevo(e, Limites::default())?;
    let s = BufWriter::with_capacity(1 << 20, std::fs::File::create(salida)?);
    let mut e = Escritor::nuevo(s, &l.cabecera().clone())?;
    let n = marcar_y4m(&mut l, &mut e, m, hilos)?;
    e.terminar()?;
    Ok(n)
}

fn marcar_carpeta(
    entrada: &Path,
    salida: &Path,
    m: &Marcador,
    hilos: usize,
) -> traze_core::Resultado<usize> {
    let s = Secuencia::abrir(entrada, Limites::default())?;
    std::fs::create_dir_all(salida)?;
    let mut siguiente = 0;
    en_orden(
        hilos,
        |i: &mut usize| {
            *i = siguiente;
            siguiente += 1;
            Ok(*i < s.archivos().len())
        },
        |i| {
            let nombre = s.archivos()[*i].file_name().unwrap_or_default();
            let img = s.cuadro(*i)?;
            let mut rgb = img.to_rgb8();
            m.marcar_rgb(&mut rgb);
            if !img.color().has_alpha() {
                rgb.save(salida.join(nombre))?;
                return Ok(());
            }
            // El canal alfa pasa intacto.
            let mut rgba = img.to_rgba8();
            for (p, m) in rgba.pixels_mut().zip(rgb.pixels()) {
                p.0[..3].copy_from_slice(&m.0);
            }
            rgba.save(salida.join(nombre))?;
            Ok(())
        },
        |_| Ok(()),
    )
}

fn detectar_video(
    copia: &Path,
    original: Option<&Path>,
    contenido: &[String],
    llaves: &[LlaveCliente],
) -> Result<Deteccion, String> {
    let mal = |e: traze_core::Error| e.to_string();
    let abrir =
        |r: &Path| abrir_clip(r).map_err(|e| format!("no se pudo abrir {}: {e}", r.display()));
    let mut s = abrir(copia)?;
    if let Some(r) = original {
        let mut o = abrir(r)?;
        let c = contenido_de_video(r).map_err(mal)?;
        return video::informado::detectar(&mut *s, &mut *o, &c, llaves)
            .map(|d| d.0)
            .map_err(mal);
    }
    video::ciego::detectar(&mut *s, &leer_contenidos(contenido)?, llaves).map_err(mal)
}

fn leer_contenidos(v: &[String]) -> Result<Vec<IdContenido>, String> {
    if v.is_empty() {
        return Err("falta --original o al menos un --contenido".into());
    }
    let c = v.iter().map(|c| IdContenido::desde_hex(c));
    c.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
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

fn detectar_imagen(
    copia: &Path,
    original: Option<&Path>,
    contenido: &[String],
    llaves: &[LlaveCliente],
) -> Result<Deteccion, String> {
    let (s, _) = abrir(copia)?;
    let (o, contenidos, modo) = match original {
        Some(r) => {
            let (o, c) = abrir(r)?;
            (Some(o), vec![c], Modo::Informado)
        }
        None => (None, leer_contenidos(contenido)?, Modo::Ciego),
    };
    imagen::detectar(&s, o.as_ref(), modo, &contenidos, llaves).map_err(|e| e.to_string())
}

fn correr(cli: Cli) -> Result<(), String> {
    match cli.orden {
        Orden::Embed {
            entrada,
            salida,
            token,
            llave,
            hilos,
        } => {
            let llave = leer_llave(&llave.map_or_else(ruta_del_entorno, Ok)?)?;
            if es_video(&entrada) {
                let hilos = hilos
                    .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |v| v.get()));
                let token = TokenComprador(token);
                let (contenido, n) = marcar_video(&entrada, &salida, &token, &llave, hilos)?;
                println!("marcada: {} ({n} cuadros)", salida.display());
                println!("contenido: {}", contenido.a_hex());
                return Ok(());
            }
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
            let d = if es_video(&sospechosa) {
                detectar_video(&sospechosa, original.as_deref(), &contenido, &llaves)?
            } else {
                detectar_imagen(&sospechosa, original.as_deref(), &contenido, &llaves)?
            };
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
