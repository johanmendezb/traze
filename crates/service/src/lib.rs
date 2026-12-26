//! Servicio HTTP delgado (E6). Traduce HTTP a llamadas de `traze-core` y pone lo que la red exige:
//! acceso por cliente, límites, cupos, logs y métricas. No guarda archivos ni sabe quién es un comprador.
//!
//! Orden de una petición a `/v1`: acceso, tamaño anunciado, lugar, cuerpo, cabeceras de imagen, cupo, turno
//! de cálculo y cálculo. Lo barato va primero para que rechazar no cueste.

pub mod admision;
pub mod clientes;
pub mod config;
mod fallo;
mod metricas;
pub mod registro;

use std::{
    io,
    net::SocketAddr,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        Arc,
    },
    time::{Duration, Instant},
};

use axum::{
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, FromRequest, Multipart, Request},
    http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use tokio::{
    net::TcpListener,
    sync::Semaphore,
    time::{timeout_at, Instant as Limite},
};
use traze_core::{
    archivo::{self, Formato, PedidoArchivo, Referencia},
    capas,
    entrada::{comprobar_cabecera, Limites},
    llaves::entropia,
    respuesta,
    sha256::{hex, Hmac},
    visible::Posicion,
    IdContenido, TokenComprador,
};

use admision::{Admision, Cupos, Lleno, Lugar};
use config::Config;
use fallo::Fallo;
use metricas::Metricas;
use registro::{Evento, Peticion, Registro};

/// Bytes máximos de un campo de texto.
const TEXTO_MAXIMO: usize = 1024;
/// Código con el que se anota una petición cuyo cliente se fue antes de la respuesta.
const CLIENTE_SE_FUE: u16 = 499;

struct Estado {
    cfg: Config,
    registro: Registro,
    metricas: Metricas,
    admision: Arc<Admision>,
    cupos: Cupos,
    turnos: Arc<Semaphore>,
    turnos_de_cliente: Vec<Arc<Semaphore>>,
    identificador: Hmac,
    contador: AtomicU64,
}

impl Estado {
    fn nuevo(cfg: Config, registro: Registro) -> io::Result<Self> {
        let n = cfg.clientes.cuantos();
        let semilla = entropia().map_err(|e| io::Error::other(e.to_string()))?;
        Ok(Self {
            admision: Admision::nueva(n, cfg.admitidas, cfg.por_cliente, cfg.memoria),
            cupos: Cupos::nuevos(n, cfg.cupo, cfg.ventana),
            turnos: Arc::new(Semaphore::new(cfg.concurrencia)),
            turnos_de_cliente: (0..n)
                .map(|_| Arc::new(Semaphore::new(cfg.calculos_por_cliente())))
                .collect(),
            identificador: Hmac::nuevo(&semilla),
            contador: AtomicU64::new(0),
            metricas: Metricas::default(),
            registro,
            cfg,
        })
    }

    /// Identificador de petición que no se puede adivinar ni dice cuántas van.
    fn peticion_id(&self) -> String {
        let n = self.contador.fetch_add(1, Relaxed);
        hex(&self.identificador.firmar(&n.to_le_bytes())[..8])
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Ruta {
    Embed,
    Detect,
    Salud,
    Metricas,
    /// Ruta que no existe.
    Otra,
    /// Ruta que existe, con otro método.
    Metodo,
}

impl Ruta {
    fn nombre(self) -> &'static str {
        match self {
            Self::Embed => "embed",
            Self::Detect => "detect",
            Self::Salud => "salud",
            Self::Metricas => "metricas",
            Self::Otra | Self::Metodo => "otra",
        }
    }
}

/// Anota la petición al soltarse, también si el cliente se fue y nadie espera la respuesta.
struct Nota {
    estado: Arc<Estado>,
    inicio: Instant,
    p: Peticion,
}

impl Drop for Nota {
    fn drop(&mut self) {
        self.p.duracion = self.inicio.elapsed();
        let p = &self.p;
        self.estado.metricas.contar(p.ruta, p.codigo, p.duracion);
        // Las sondas de salud llenarían el log.
        if p.ruta != Ruta::Salud.nombre() {
            self.estado.registro.anotar(Evento::Peticion(p));
        }
    }
}

fn rutas(e: Arc<Estado>) -> Router {
    let manejar = |ruta: Ruta| {
        let e = e.clone();
        move |req: Request| atender(e, ruta, req)
    };
    let otro = || manejar(Ruta::Metodo);
    Router::new()
        .route("/v1/embed", post(manejar(Ruta::Embed)).fallback(otro()))
        .route("/v1/detect", post(manejar(Ruta::Detect)).fallback(otro()))
        .route("/salud", get(manejar(Ruta::Salud)).fallback(otro()))
        .route("/metricas", get(manejar(Ruta::Metricas)).fallback(otro()))
        .fallback(manejar(Ruta::Otra))
        .layer(DefaultBodyLimit::max(e.cfg.limites.bytes as usize))
}

async fn atender(e: Arc<Estado>, ruta: Ruta, req: Request) -> Response {
    let mut nota = Nota {
        inicio: Instant::now(),
        p: Peticion {
            id: e.peticion_id(),
            ruta: ruta.nombre(),
            codigo: CLIENTE_SE_FUE,
            cliente: None,
            error: None,
            bytes: None,
            duracion: Duration::ZERO,
            espera: None,
            calculo: None,
        },
        estado: e.clone(),
    };
    let r = match ruta {
        Ruta::Embed | Ruta::Detect => v1(&e, ruta, req, &mut nota).await,
        Ruta::Salud => Ok(json(format!(
            "{{\"estado\":\"ok\",\"version\":\"{}\"}}\n",
            env!("CARGO_PKG_VERSION")
        ))),
        Ruta::Metricas => ver_metricas(&e, req.headers()),
        Ruta::Otra => Err(Fallo::nuevo(
            StatusCode::NOT_FOUND,
            "ruta_desconocida",
            "Esa ruta no existe.",
        )),
        Ruta::Metodo => Err(Fallo::nuevo(
            StatusCode::METHOD_NOT_ALLOWED,
            "metodo_no_admitido",
            "Esa ruta no admite ese método.",
        )),
    };
    let mut r = r.unwrap_or_else(|f| {
        nota.p.error = Some(f.codigo);
        f.into_response()
    });
    nota.p.codigo = r.status().as_u16();
    let h = r.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&nota.p.id) {
        h.insert(HeaderName::from_static("x-peticion-id"), v);
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

fn con_tipo(cuerpo: impl Into<Body>, tipo: &'static str) -> Response {
    let mut r = Response::new(cuerpo.into());
    r.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(tipo));
    r
}

fn json(cuerpo: String) -> Response {
    con_tipo(cuerpo, "application/json")
}

fn sin_acceso() -> Fallo {
    Fallo::nuevo(
        StatusCode::UNAUTHORIZED,
        "sin_acceso",
        "Falta un acceso válido.",
    )
}

/// El acceso de `Authorization: Bearer`.
fn acceso(h: &HeaderMap) -> Result<&[u8], Fallo> {
    let v = h.get(header::AUTHORIZATION).ok_or_else(sin_acceso)?;
    v.as_bytes().strip_prefix(b"Bearer ").ok_or_else(sin_acceso)
}

/// Pide el acceso del operador: los contadores dicen si una detección acertó.
fn ver_metricas(e: &Estado, h: &HeaderMap) -> Result<Response, Fallo> {
    if !e.cfg.clientes.es_operador(acceso(h)?) {
        return Err(sin_acceso());
    }
    let t = e.metricas.texto(e.admision.dentro());
    Ok(con_tipo(t, "text/plain; version=0.0.4"))
}

/// Trabajo listo para calcular, con las entradas ya comprobadas.
enum Trabajo {
    Embed(Bytes, PedidoArchivo),
    Detect(Bytes, Contra),
}

enum Contra {
    Original(Bytes),
    Contenidos(Vec<IdContenido>),
}

enum Hecho {
    Marcado(archivo::ArchivoMarcado),
    /// Respuesta JSON y si hubo acusados.
    Detectado(String, bool),
}

async fn v1(e: &Arc<Estado>, ruta: Ruta, req: Request, nota: &mut Nota) -> Result<Response, Fallo> {
    let limite = Limite::now() + e.cfg.tiempo;
    let cliente = (e.cfg.clientes)
        .autenticar(acceso(req.headers())?)
        .ok_or_else(sin_acceso)?;
    nota.p.cliente = Some(e.cfg.clientes.cliente(cliente).nombre.clone());

    let maximo = e.cfg.limites.bytes;
    let anunciado = (req.headers().get(header::CONTENT_LENGTH))
        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
    nota.p.bytes = anunciado;
    if anunciado.is_some_and(|n| n > maximo) {
        return Err(cuerpo_grande(maximo));
    }
    // Sin tamaño anunciado se reserva el máximo.
    let lugar = (e.admision.entrar(cliente, anunciado.unwrap_or(maximo))).map_err(|l| {
        let (codigo, m) = match l {
            Lleno::Cliente => (
                "demasiadas_peticiones",
                "Tienes demasiadas peticiones en curso.",
            ),
            Lleno::Servicio => ("servicio_lleno", "El servicio está lleno."),
        };
        Fallo::nuevo(StatusCode::TOO_MANY_REQUESTS, codigo, m).reintentar_en(Duration::ZERO)
    })?;
    if ruta == Ruta::Detect {
        // Se comprueba antes de subir el archivo y se gasta al calcular.
        (e.cupos.comprobar(cliente, Instant::now())).map_err(sin_cupo)?;
    }

    let multiparte = (req.headers().get(header::CONTENT_TYPE))
        .is_some_and(|t| t.as_bytes().starts_with(b"multipart/form-data"));
    if !multiparte {
        return Err(Fallo::nuevo(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "tipo_no_admitido",
            "El cuerpo debe ser multipart/form-data.",
        ));
    }
    let partes = Multipart::from_request(req, &())
        .await
        .map_err(|_| Fallo::pedido("Falta el separador del cuerpo multipart."))?;
    let trabajo = timeout_at(limite, leer_trabajo(e, ruta, partes))
        .await
        .map_err(|_| {
            Fallo::nuevo(
                StatusCode::REQUEST_TIMEOUT,
                "subida_lenta",
                "El archivo tardó demasiado en llegar.",
            )
        })??;
    calcular(e, cliente, lugar, trabajo, limite, nota).await
}

fn cuerpo_grande(maximo: u64) -> Fallo {
    Fallo::nuevo(
        StatusCode::PAYLOAD_TOO_LARGE,
        "cuerpo_grande",
        format!("El cuerpo pasa del máximo de {maximo} bytes."),
    )
}

fn sin_cupo(falta: Duration) -> Fallo {
    Fallo::nuevo(
        StatusCode::TOO_MANY_REQUESTS,
        "sin_cupo",
        "Ya usaste tus detecciones de este periodo.",
    )
    .reintentar_en(falta)
}

fn tiempo_agotado() -> Fallo {
    Fallo::nuevo(
        StatusCode::SERVICE_UNAVAILABLE,
        "tiempo_agotado",
        "La petición pasó del tiempo máximo.",
    )
    .reintentar_en(Duration::from_secs(4))
}

/// Campos de la petición. Uno desconocido o repetido es un error: un nombre mal escrito no puede dejar una
/// copia sin su capa.
async fn leer_trabajo(e: &Arc<Estado>, ruta: Ruta, mut m: Multipart) -> Result<Trabajo, Fallo> {
    let (archivos, textos): (&[&str], &[&str]) = if ruta == Ruta::Embed {
        let t = &[
            "token",
            "visible",
            "posicion",
            "invisible",
            "metadatos",
            "formato",
        ];
        (&["archivo"], t)
    } else {
        (&["sospechosa", "original"], &["contenido"])
    };
    let maximo = e.cfg.limites.bytes;
    let mal = |f: axum::extract::multipart::MultipartError| {
        if f.status() == StatusCode::PAYLOAD_TOO_LARGE {
            cuerpo_grande(maximo)
        } else {
            Fallo::pedido("El cuerpo multipart está mal formado.")
        }
    };
    let mut bytes: Vec<(&str, Bytes)> = Vec::new();
    let mut campos: Vec<(&str, String)> = Vec::new();
    let mut contenidos = Vec::new();
    while let Some(mut c) = m.next_field().await.map_err(mal)? {
        let nombre = c.name().unwrap_or_default();
        let busca = |v: &[&'static str]| v.iter().copied().find(|n| *n == nombre);
        if let Some(n) = busca(archivos) {
            if bytes.iter().any(|b| b.0 == n) {
                return Err(Fallo::pedido(format!("El campo {n} está repetido.")));
            }
            bytes.push((n, c.bytes().await.map_err(mal)?));
            continue;
        }
        let n = busca(textos).ok_or_else(|| Fallo::pedido("Hay un campo desconocido."))?;
        let mut t = Vec::new();
        while let Some(b) = c.chunk().await.map_err(mal)? {
            if t.len() + b.len() > TEXTO_MAXIMO {
                return Err(Fallo::pedido(format!("El campo {n} es demasiado largo.")));
            }
            t.extend_from_slice(&b);
        }
        let t = String::from_utf8(t)
            .map_err(|_| Fallo::pedido(format!("El campo {n} no es texto UTF-8.")))?;
        if n == "contenido" {
            if contenidos.len() >= e.cfg.contenidos {
                let m = format!("Se admiten hasta {} contenidos.", e.cfg.contenidos);
                return Err(Fallo::pedido(m));
            }
            contenidos.push(IdContenido::desde_hex(&t)?);
        } else if campos.iter().any(|c| c.0 == n) {
            return Err(Fallo::pedido(format!("El campo {n} está repetido.")));
        } else {
            campos.push((n, t));
        }
    }

    // Leer una cabecera es rápido, pero el archivo lo elige otro: va fuera del runtime.
    let limites = e.cfg.limites;
    let revisar = bytes.clone();
    tokio::task::spawn_blocking(move || {
        (revisar.iter()).try_for_each(|(_, b)| comprobar_imagen(b, &limites))
    })
    .await
    .map_err(|_| Fallo::interno())??;

    let mut tomar = |n: &str| {
        let i = bytes.iter().position(|b| b.0 == n)?;
        Some(bytes.swap_remove(i).1)
    };
    let falta = |n: &str| Fallo::pedido(format!("Falta el campo {n}."));
    if ruta == Ruta::Embed {
        let archivo = tomar("archivo").ok_or_else(|| falta("archivo"))?;
        return Ok(Trabajo::Embed(archivo, pedido_de(campos)?));
    }
    let copia = tomar("sospechosa").ok_or_else(|| falta("sospechosa"))?;
    let contra = match (tomar("original"), contenidos.is_empty()) {
        (Some(o), true) => Contra::Original(o),
        (None, false) => Contra::Contenidos(contenidos),
        _ => {
            return Err(Fallo::pedido(
                "Envía el original o al menos un contenido, no los dos.",
            ))
        }
    };
    Ok(Trabajo::Detect(copia, contra))
}

fn comprobar_imagen(b: &[u8], limites: &Limites) -> Result<(), Fallo> {
    if b.starts_with(b"YUV4MPEG2") {
        return Err(Fallo::nuevo(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "video_no_admitido",
            "El servicio solo recibe imágenes. El video se marca con la CLI.",
        ));
    }
    Formato::de_bytes(b)?;
    comprobar_cabecera(b, limites)?;
    Ok(())
}

fn pedido_de(campos: Vec<(&str, String)>) -> Result<PedidoArchivo, Fallo> {
    let mut p = PedidoArchivo::nuevo(TokenComprador(String::new()));
    let logico = |n: &str, v: &str| match v {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(Fallo::pedido(format!(
            "El campo {n} debe ser true o false."
        ))),
    };
    for (n, v) in campos {
        match n {
            "token" => p.token = TokenComprador(v),
            "visible" => p.visible = Some(v),
            "posicion" => {
                p.posicion = match v.as_str() {
                    "abajo" => Posicion::Abajo,
                    "centro" => Posicion::Centro,
                    "arriba" => Posicion::Arriba,
                    _ => return Err(Fallo::pedido("La posición es abajo, centro o arriba.")),
                }
            }
            "invisible" => p.invisible = logico(n, &v)?,
            "metadatos" => p.metadatos = logico(n, &v)?,
            _ => p.formato = Some(Formato::de_nombre(&v)?),
        }
    }
    capas::indice_de_token(&p.token)?;
    Ok(p)
}

/// Cuenta un cálculo en curso mientras vive.
struct EnCurso(Arc<Estado>);

impl Drop for EnCurso {
    fn drop(&mut self) {
        self.0.metricas.calculos.fetch_sub(1, Relaxed);
    }
}

/// Marca el cálculo como abandonado si la petición se suelta antes de que termine.
struct Espera {
    estado: Arc<Estado>,
    abandonado: Arc<AtomicBool>,
    llego: bool,
}

impl Drop for Espera {
    fn drop(&mut self) {
        if !self.llego {
            self.abandonado.store(true, Relaxed);
            self.estado.metricas.abandonados.fetch_add(1, Relaxed);
        }
    }
}

/// Espera turno y calcula fuera del runtime. Un cálculo no se puede interrumpir: si se corta la respuesta,
/// sigue hasta el final. Por eso el turno, el lugar y la memoria reservada viajan con él y no con la
/// petición. Así, repetir peticiones que se cortan no acumula más trabajo que el permitido.
async fn calcular(
    e: &Arc<Estado>,
    cliente: usize,
    lugar: Lugar,
    trabajo: Trabajo,
    limite: Limite,
    nota: &mut Nota,
) -> Result<Response, Fallo> {
    let cola = Instant::now();
    let turnos = async {
        let suyo = e.turnos_de_cliente[cliente].clone().acquire_owned().await;
        (suyo, e.turnos.clone().acquire_owned().await)
    };
    let turnos = timeout_at(limite, turnos).await;
    nota.p.espera = Some(cola.elapsed());
    let turnos = turnos.map_err(|_| tiempo_agotado())?;
    let es_deteccion = matches!(trabajo, Trabajo::Detect(..));
    if es_deteccion {
        // Desde aquí la detección cuenta, termine como termine.
        (e.cupos.gastar(cliente, Instant::now())).map_err(sin_cupo)?;
    }

    e.metricas.calculos.fetch_add(1, Relaxed);
    let en_curso = EnCurso(e.clone());
    let abandonado = Arc::new(AtomicBool::new(false));
    let mut espera = Espera {
        estado: e.clone(),
        abandonado: abandonado.clone(),
        llego: false,
    };
    let id = nota.p.id.clone();
    let inicio = Instant::now();
    let tarea = tokio::task::spawn_blocking(move || {
        let _reservado = (turnos, lugar);
        let e = &en_curso.0;
        let r = ejecutar(e, cliente, &id, &trabajo);
        if abandonado.load(Relaxed) {
            e.registro.anotar(Evento::CalculoAbandonado {
                peticion: &id,
                calculo: inicio.elapsed(),
            });
        }
        r
    });
    let r = timeout_at(limite, tarea).await;
    nota.p.calculo = Some(inicio.elapsed());
    let r = r.map_err(|_| tiempo_agotado())?;
    espera.llego = true;
    match r.map_err(|_| Fallo::interno())?? {
        Hecho::Marcado(m) => {
            let mut r = con_tipo(m.bytes, m.formato.tipo_mime());
            let v = HeaderValue::from_str(&m.contenido.a_hex()).map_err(|_| Fallo::interno())?;
            r.headers_mut()
                .insert(HeaderName::from_static("x-traze-contenido"), v);
            Ok(r)
        }
        Hecho::Detectado(t, marca) => {
            let m = &e.metricas;
            let c = if marca { &m.con_marca } else { &m.sin_marca };
            c.fetch_add(1, Relaxed);
            Ok(json(t))
        }
    }
}

/// Solo usa las llaves del cliente que se autenticó.
fn ejecutar(e: &Estado, cliente: usize, peticion: &str, trabajo: &Trabajo) -> Result<Hecho, Fallo> {
    #[cfg(test)]
    panico::inyectar();
    let c = e.cfg.clientes.cliente(cliente);
    let limites = &e.cfg.limites;
    match trabajo {
        Trabajo::Embed(b, p) => Ok(Hecho::Marcado(archivo::marcar(b, p, c.activa(), limites)?)),
        Trabajo::Detect(b, contra) => {
            let r = match contra {
                Contra::Original(o) => Referencia::Original(o),
                Contra::Contenidos(c) => Referencia::Contenidos(c),
            };
            let (d, t) = archivo::detectar_con_tiempos(b, r, c.llaves(), limites)?;
            if e.cfg.depuracion {
                e.registro.anotar(Evento::Etapas {
                    peticion,
                    decodificar: t.decodificar,
                    alinear: t.alinear,
                    detectar: t.detectar,
                });
            }
            let marca = !d.acusados.is_empty();
            Ok(Hecho::Detectado(respuesta::json(&d, e.cfg.detalle), marca))
        }
    }
}

/// Atiende hasta que el proceso termine. Avisa la dirección real cuando ya escucha.
pub async fn servir(
    cfg: Config,
    registro: Registro,
    escuchando: impl FnOnce(SocketAddr),
) -> io::Result<()> {
    cfg.comprobar().map_err(io::Error::other)?;
    let escucha = TcpListener::bind(cfg.direccion).await?;
    let direccion = escucha.local_addr()?;
    registro.anotar(Evento::Arranque {
        direccion,
        clientes: cfg.clientes.cuantos(),
        muestra_puntaje: cfg.detalle == respuesta::Detalle::Completo,
    });
    let e = Arc::new(Estado::nuevo(cfg, registro)?);
    escuchando(direccion);
    axum::serve(escucha, rutas(e)).await
}

/// Runtime del servicio. Los hilos asíncronos solo mueven bytes; el cálculo va en los de bloqueo, que
/// también tienen tope.
pub fn correr(cfg: Config, registro: Registro, listo: impl FnOnce(SocketAddr)) -> io::Result<()> {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        // Un cálculo por turno, más las revisiones de cabecera.
        .max_blocking_threads(cfg.concurrencia + 8)
        .enable_all()
        .build()?
        .block_on(servir(cfg, registro, listo))
}

/// Levanta el servicio en otro hilo y devuelve su dirección. Para pruebas: vive hasta que termina el
/// proceso.
pub fn arrancar_en_hilo(mut cfg: Config, registro: Registro) -> SocketAddr {
    cfg.direccion = SocketAddr::from(([127, 0, 0, 1], 0));
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        correr(cfg, registro, move |d| {
            let _ = tx.send(d);
        })
    });
    rx.recv().expect("el servicio no arrancó")
}

#[cfg(test)]
mod panico;
