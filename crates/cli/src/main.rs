//! CLI delgada sobre traze-core. Las llaves se leen de un archivo fuera del repositorio o de una
//! variable de entorno, nunca de argumentos que queden en el historial.
//!
//! Códigos de salida: 0 bien (en `detect`, hay marca), 1 sin marca, 2 entrada o argumentos inválidos y 3
//! error interno o de escritura.

use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use traze_core::{
    archivo::{self, Formato, PedidoArchivo, Referencia},
    capas,
    entrada::{comprobar_cabecera, Limites},
    json,
    llaves::entropia,
    metadatos,
    respuesta::{self, Detalle},
    sha256::{hex, sha256, Sha256},
    video::{
        self,
        marcar::{en_orden, marcar_y4m},
        png::Secuencia,
        y4m::{Escritor, Indexado, Lector},
        Clip, Marcador,
    },
    visible::Posicion,
    Deteccion, IdContenido, IdLlave, LlaveCliente, TokenComprador,
};

/// Variable de entorno con la ruta del archivo de llave, si no se pasa `--llave`.
const VARIABLE_LLAVE: &str = "TRAZE_LLAVE_ARCHIVO";

const SIN_MARCA: u8 = 1;
const ENTRADA_INVALIDA: u8 = 2;
const ERROR_INTERNO: u8 = 3;

/// Error con su código de salida. Un texto suelto es una entrada inválida.
struct Falla(u8, String);

impl From<String> for Falla {
    fn from(m: String) -> Self {
        Self(ENTRADA_INVALIDA, m)
    }
}

impl From<&str> for Falla {
    fn from(m: &str) -> Self {
        m.to_string().into()
    }
}

#[derive(Clone, Copy, Default, PartialEq, ValueEnum)]
enum Salida {
    #[default]
    Texto,
    Json,
}

#[derive(Clone, Copy, Default, ValueEnum)]
enum Banda {
    #[default]
    Abajo,
    Centro,
    Arriba,
}

#[derive(Parser)]
#[command(
    name = "traze",
    version = env!("TRAZE_VERSION"),
    about = "Marca de agua por comprador y rastreo de filtraciones",
    after_help = "Códigos de salida: 0 bien (en detect, hay marca), 1 sin marca, 2 entrada inválida, 3 error interno."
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
        /// Texto que se ve en la copia, por ejemplo el usuario del comprador. Solo imágenes.
        #[arg(long)]
        visible: Option<String>,
        /// Banda del texto visible.
        #[arg(long, value_enum, default_value_t)]
        posicion: Banda,
        /// Escribe una referencia opaca en los metadatos. Solo PNG y JPEG.
        #[arg(long)]
        metadatos: bool,
        /// No escribe la huella. La copia no se podrá rastrear.
        #[arg(long)]
        sin_invisible: bool,
        #[arg(long, value_enum, default_value_t)]
        formato: Salida,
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
        /// En JSON sale lo mismo que responde el servicio, sin puntajes.
        #[arg(long, value_enum, default_value_t)]
        formato: Salida,
        /// Agrega los puntajes al JSON. No los muestres a un comprador: con ellos puede ajustar una copia
        /// hasta borrar la huella.
        #[arg(long)]
        puntaje: bool,
    },
    /// Crea una llave de cliente con permisos 0600. No escribe sobre un archivo que ya existe.
    Keygen {
        salida: PathBuf,
        /// Identificador de la llave, no secreto. Al rotar usa uno nuevo.
        #[arg(long, default_value_t = 0)]
        id: u8,
        /// Crea en su lugar un acceso para el servicio HTTP e imprime la línea que va en el archivo de
        /// clientes.
        #[arg(long, conflicts_with = "id")]
        acceso: bool,
    },
    /// Muestra lo que se sabe de un archivo sin detectar: medidas, contenido y metadatos, o el
    /// identificador de una llave.
    Inspect {
        archivo: PathBuf,
        /// Contenido del original. Con --llave, busca a qué comprador apunta la referencia de los
        /// metadatos. Es una pista y no una prueba.
        #[arg(long, requires = "llave")]
        contenido: Option<String>,
        #[arg(long, requires = "contenido")]
        llave: Option<PathBuf>,
        #[arg(long, value_enum, default_value_t)]
        formato: Salida,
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

/// Lee un archivo dentro del peso máximo de DEC-024. Los demás límites los comprueba el núcleo.
fn leer(ruta: &Path) -> Result<Vec<u8>, String> {
    let mal = |e: String| format!("no se pudo abrir {}: {e}", ruta.display());
    let peso = std::fs::metadata(ruta)
        .map_err(|e| mal(e.to_string()))?
        .len();
    (Limites::default().comprobar_bytes(peso)).map_err(|e| mal(e.to_string()))?;
    std::fs::read(ruta).map_err(|e| mal(e.to_string()))
}

/// Escribir sobre la entrada destruiría el original, que hace falta para detectar.
fn comprobar_salida(entrada: &Path, salida: &Path) -> Result<(), String> {
    match (entrada.canonicalize(), salida.canonicalize()) {
        (Ok(a), Ok(b)) if a == b => Err("la salida no puede ser la misma que la entrada".into()),
        _ => Ok(()),
    }
}

/// Crea un archivo que solo puede leer su dueño. Falla si ya existe.
fn crear_secreto(ruta: &Path, texto: &str) -> Result<(), Falla> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let mal = |e| format!("no se pudo crear {}: {e}", ruta.display());
    let mut f = o.open(ruta).map_err(mal)?;
    (f.write_all(texto.as_bytes()).and_then(|()| f.sync_all()))
        .map_err(|e| Falla(ERROR_INTERNO, mal(e)))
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

fn detectar_imagen(
    copia: &Path,
    original: Option<&Path>,
    contenido: &[String],
    llaves: &[LlaveCliente],
) -> Result<Deteccion, String> {
    let limites = Limites::default();
    let s = leer(copia)?;
    let r = match original {
        Some(r) => archivo::detectar(&s, Referencia::Original(&leer(r)?), llaves, &limites),
        None => {
            let c = leer_contenidos(contenido)?;
            archivo::detectar(&s, Referencia::Contenidos(&c), llaves, &limites)
        }
    };
    r.map_err(|e| format!("no se pudo detectar en {}: {e}", copia.display()))
}

fn imprimir_deteccion(d: &Deteccion) {
    let Some(primero) = d.acusados.first() else {
        println!(
            "sin marca (puntaje máximo {:.1} sigma, umbral {:.1})",
            d.puntaje_maximo, d.umbral
        );
        return;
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
}

fn imprimir_embed(formato: Salida, salida: &Path, contenido: &IdContenido, cuadros: Option<usize>) {
    let (ruta, c) = (salida.display().to_string(), contenido.a_hex());
    if formato == Salida::Json {
        println!(
            "{{\"esquema\":1,\"salida\":{},\"contenido\":\"{c}\",\"cuadros\":{}}}",
            json::cadena(&ruta),
            cuadros.map_or("null".into(), |n| n.to_string())
        );
        return;
    }
    match cuadros {
        Some(n) => println!("marcada: {ruta} ({n} cuadros)"),
        None => println!("marcada: {ruta}"),
    }
    println!("contenido: {c}");
}

fn inspeccionar(
    ruta: &Path,
    pista: Option<(IdContenido, LlaveCliente)>,
    formato: Salida,
) -> Result<(), Falla> {
    // Campos en orden, con el valor ya en JSON.
    let mut campos: Vec<(&str, String)> = Vec::new();
    if es_video(ruta) {
        let mal = |e: traze_core::Error| format!("no se pudo abrir {}: {e}", ruta.display());
        let n = abrir_clip(ruta).map_err(mal)?.cuadros();
        campos.push(("tipo", json::cadena("video")));
        campos.push(("cuadros", n.to_string()));
        let c = contenido_de_video(ruta).map_err(mal)?;
        campos.push(("contenido", json::cadena(&c.a_hex())));
    } else {
        let bytes = leer(ruta)?;
        if let Ok(f) = Formato::de_bytes(&bytes) {
            let (w, h) = comprobar_cabecera(&bytes, &Limites::default())
                .map_err(|e| format!("no se pudo abrir {}: {e}", ruta.display()))?;
            campos.push(("tipo", json::cadena("imagen")));
            campos.push(("formato", json::cadena(f.nombre())));
            campos.push(("ancho", w.to_string()));
            campos.push(("alto", h.to_string()));
            let c = IdContenido::de_bytes(&bytes).a_hex();
            campos.push(("contenido", json::cadena(&c)));
            let m = metadatos::leer(&bytes);
            if let Some(m) = &m {
                campos.push(("version", m.version.to_string()));
                campos.push(("id_llave", m.id_llave.0.to_string()));
                campos.push(("referencia", json::cadena(&m.referencia_hex())));
            }
            if let Some((c, k)) = &pista {
                let t = m.and_then(|m| archivo::comprador_de(&m, c, k));
                let t = t.map_or("null".into(), |t| json::cadena(&t.0));
                campos.push(("comprador_segun_metadatos", t));
            }
        } else {
            let k = leer_llave(ruta)
                .map_err(|e| format!("no es una imagen, un video ni una llave válida: {e}"))?;
            campos.push(("tipo", json::cadena("llave")));
            campos.push(("id_llave", k.id().0.to_string()));
        }
    }
    if formato == Salida::Json {
        let c: Vec<String> = campos.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect();
        println!("{{\"esquema\":1,{}}}", c.join(","));
    } else {
        for (k, v) in campos {
            println!("{}: {}", k.replace('_', " "), v.trim_matches('"'));
        }
    }
    Ok(())
}

fn correr(cli: Cli) -> Result<ExitCode, Falla> {
    match cli.orden {
        Orden::Embed {
            entrada,
            salida,
            token,
            llave,
            hilos,
            visible,
            posicion,
            metadatos,
            sin_invisible,
            formato,
        } => {
            let llave = leer_llave(&llave.map_or_else(ruta_del_entorno, Ok)?)?;
            comprobar_salida(&entrada, &salida)?;
            let token = TokenComprador(token);
            if es_video(&entrada) {
                if visible.is_some() || metadatos || sin_invisible {
                    return Err("en video solo se escribe la capa invisible".into());
                }
                let hilos = hilos
                    .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |v| v.get()));
                let (contenido, n) = marcar_video(&entrada, &salida, &token, &llave, hilos)?;
                imprimir_embed(formato, &salida, &contenido, Some(n));
                return Ok(ExitCode::SUCCESS);
            }
            let extension = salida.extension().and_then(|e| e.to_str()).unwrap_or("");
            let mut pedido = PedidoArchivo::nuevo(token);
            pedido.visible = visible;
            pedido.posicion = match posicion {
                Banda::Abajo => Posicion::Abajo,
                Banda::Centro => Posicion::Centro,
                Banda::Arriba => Posicion::Arriba,
            };
            pedido.invisible = !sin_invisible;
            pedido.metadatos = metadatos;
            pedido.formato = Some(Formato::de_nombre(extension).map_err(|e| e.to_string())?);
            let m = archivo::marcar(&leer(&entrada)?, &pedido, &llave, &Limites::default())
                .map_err(|e| format!("no se pudo marcar {}: {e}", entrada.display()))?;
            std::fs::write(&salida, &m.bytes).map_err(|e| {
                let m = format!("no se pudo guardar {}: {e}", salida.display());
                Falla(ERROR_INTERNO, m)
            })?;
            imprimir_embed(formato, &salida, &m.contenido, None);
        }
        Orden::Detect {
            sospechosa,
            original,
            contenido,
            llave,
            formato,
            puntaje,
        } => {
            if puntaje && formato != Salida::Json {
                return Err("--puntaje solo aplica con --formato json".into());
            }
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
            match (formato, puntaje) {
                (Salida::Texto, _) => imprimir_deteccion(&d),
                (Salida::Json, false) => print!("{}", respuesta::json(&d, Detalle::Reducido)),
                (Salida::Json, true) => print!("{}", respuesta::json(&d, Detalle::Completo)),
            }
            if d.acusados.is_empty() {
                return Ok(ExitCode::from(SIN_MARCA));
            }
        }
        Orden::Keygen { salida, id, acceso } => {
            let interno = |e: traze_core::Error| Falla(ERROR_INTERNO, e.to_string());
            if acceso {
                let acceso = hex(&entropia().map_err(interno)?);
                crear_secreto(&salida, &format!("{acceso}\n"))?;
                println!("acceso {}", hex(&sha256(acceso.as_bytes())));
            } else {
                let k = LlaveCliente::generar(IdLlave(id)).map_err(interno)?;
                crear_secreto(&salida, &k.a_texto())?;
                println!("llave {id} creada: {}", salida.display());
            }
        }
        Orden::Inspect {
            archivo,
            contenido,
            llave,
            formato,
        } => {
            let pista = match (contenido, llave) {
                (Some(c), Some(k)) => {
                    let c = IdContenido::desde_hex(&c).map_err(|e| e.to_string())?;
                    Some((c, leer_llave(&k)?))
                }
                _ => None,
            };
            inspeccionar(&archivo, pista, formato)?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match std::panic::catch_unwind(|| correr(cli)) {
        Ok(Ok(c)) => c,
        Ok(Err(Falla(codigo, m))) => {
            eprintln!("traze: {m}");
            ExitCode::from(codigo)
        }
        Err(_) => ExitCode::from(ERROR_INTERNO),
    }
}
