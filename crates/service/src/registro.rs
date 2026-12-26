//! Logs en líneas JSON. La lista blanca son los tipos de este archivo: no hay forma de registrar un texto
//! que venga de la petición (DEC-021).

use std::{
    io::Write,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use traze_core::json::cadena;

use crate::admision::tomar;

/// Lo que se sabe de una petición al terminar.
#[derive(Clone, Debug)]
pub struct Peticion {
    /// Generado por el servicio. No se acepta uno de fuera.
    pub id: String,
    pub ruta: &'static str,
    pub codigo: u16,
    /// Nombre del archivo de clientes.
    pub cliente: Option<String>,
    pub error: Option<&'static str>,
    /// Bytes que anunció la petición.
    pub bytes: Option<u64>,
    pub duracion: Duration,
    /// Cola antes de empezar a calcular.
    pub espera: Option<Duration>,
    pub calculo: Option<Duration>,
}

pub enum Evento<'a> {
    Arranque {
        direccion: SocketAddr,
        clientes: usize,
        muestra_puntaje: bool,
    },
    Peticion(&'a Peticion),
    /// Terminó un cálculo cuya respuesta ya se había cortado.
    CalculoAbandonado {
        peticion: &'a str,
        calculo: Duration,
    },
    /// Cuánto tardó cada etapa de una detección. Solo tiempos: nada de lo que se halló.
    Etapas {
        peticion: &'a str,
        decodificar: Duration,
        alinear: Duration,
        detectar: Duration,
    },
    /// Solo el lugar del código: el mensaje podría traer datos.
    Panico {
        archivo: &'a str,
        linea: u32,
    },
}

type Lineas = Arc<Mutex<Vec<String>>>;

#[derive(Clone, Default)]
pub struct Registro {
    /// Solo en las pruebas.
    captura: Option<Lineas>,
}

impl Registro {
    pub fn capturado() -> (Self, Lineas) {
        let v = Lineas::default();
        let r = Self {
            captura: Some(v.clone()),
        };
        (r, v)
    }

    pub fn anotar(&self, e: Evento) {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let l = format!("{{\"ts_ms\":{ts},{}}}\n", campos(&e));
        match &self.captura {
            Some(v) => tomar(v).push(l),
            // Si nadie lee stderr, el servicio sigue.
            None => drop(std::io::stderr().lock().write_all(l.as_bytes())),
        }
    }
}

fn ms(d: Duration) -> String {
    format!("{:.1}", d.as_secs_f64() * 1e3)
}

fn campos(e: &Evento) -> String {
    match e {
        Evento::Arranque {
            direccion,
            clientes,
            muestra_puntaje,
        } => format!(
            "\"nivel\":{},\"evento\":\"arranque\",\"direccion\":\"{direccion}\",\"clientes\":{clientes},\"muestra_puntaje\":{muestra_puntaje}",
            if *clientes == 0 || *muestra_puntaje { "\"aviso\"" } else { "\"info\"" }
        ),
        Evento::Peticion(p) => {
            let nivel = if p.codigo >= 500 { "error" } else { "info" };
            let mut s = format!(
                "\"nivel\":\"{nivel}\",\"evento\":\"peticion\",\"peticion_id\":{},\"ruta\":\"{}\",\"codigo\":{},\"duracion_ms\":{}",
                cadena(&p.id), p.ruta, p.codigo, ms(p.duracion)
            );
            let mut otro = |n: &str, v: Option<String>| {
                if let Some(v) = v {
                    s += &format!(",\"{n}\":{v}");
                }
            };
            otro("cliente", p.cliente.as_deref().map(cadena));
            otro("error", p.error.map(cadena));
            otro("bytes", p.bytes.map(|b| b.to_string()));
            otro("espera_ms", p.espera.map(ms));
            otro("calculo_ms", p.calculo.map(ms));
            s
        }
        Evento::CalculoAbandonado { peticion, calculo } => format!(
            "\"nivel\":\"aviso\",\"evento\":\"calculo_abandonado\",\"peticion_id\":{},\"calculo_ms\":{}",
            cadena(peticion), ms(*calculo)
        ),
        Evento::Etapas {
            peticion,
            decodificar,
            alinear,
            detectar,
        } => format!(
            "\"nivel\":\"depuracion\",\"evento\":\"etapas\",\"peticion_id\":{},\"decodificar_ms\":{},\"alinear_ms\":{},\"detectar_ms\":{}",
            cadena(peticion), ms(*decodificar), ms(*alinear), ms(*detectar)
        ),
        Evento::Panico { archivo, linea } => format!(
            "\"nivel\":\"error\",\"evento\":\"panico\",\"archivo\":{},\"linea\":{linea}",
            cadena(archivo)
        ),
    }
}
