//! Cliente HTTP mínimo y clientes de prueba con llaves generadas por semilla.
#![allow(dead_code)]

use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    time::Duration,
};

use traze_core::{
    archivo::{codificar, Formato},
    json::{leer, Valor},
    rng::Rng,
    sha256::{hex, sha256},
    IdLlave, LlaveCliente,
};
use traze_synth::Escena;

pub fn llave(id: u8, semilla: u64) -> LlaveCliente {
    let mut r = Rng::con_semilla(semilla);
    let mut b = [0; 32];
    b.as_chunks_mut::<8>()
        .0
        .iter_mut()
        .for_each(|c| c.copy_from_slice(&r.siguiente().to_le_bytes()));
    LlaveCliente::nueva(IdLlave(id), b)
}

/// Acceso de prueba de un nombre, en claro.
pub fn acceso(nombre: &str) -> String {
    hex(&sha256(format!("acceso de prueba de {nombre}").as_bytes()))
}

/// Texto del archivo de clientes. La primera llave de cada uno es la activa. Agrega un operador.
pub fn archivo_de_clientes(v: &[(&str, &[LlaveCliente])]) -> String {
    let huella = |n: &str| hex(&sha256(acceso(n).as_bytes()));
    let mut s = format!("operador {}\n", huella("operador"));
    for (n, llaves) in v {
        s += &format!("cliente {n}\nacceso {}\n", huella(n));
        for (i, k) in llaves.iter().enumerate() {
            let cual = if i == 0 { "activa" } else { "anterior" };
            s += &format!("llave {cual} {}", k.a_texto());
        }
    }
    s
}

pub fn imagen(semilla: u64, w: u32, h: u32) -> Vec<u8> {
    let i = traze_synth::imagen(Escena::Mezcla, w, h, &mut Rng::con_semilla(semilla));
    codificar(&image_dinamica(i), Formato::Png).unwrap()
}

fn image_dinamica(i: image::RgbImage) -> image::DynamicImage {
    image::DynamicImage::ImageRgb8(i)
}

pub struct Respuesta {
    pub codigo: u16,
    pub cabeceras: Vec<(String, String)>,
    pub cuerpo: Vec<u8>,
}

impl Respuesta {
    pub fn cabecera(&self, n: &str) -> Option<&str> {
        let c = self.cabeceras.iter().find(|(k, _)| k == n);
        c.map(|(_, v)| v.as_str())
    }
    pub fn texto(&self) -> String {
        String::from_utf8_lossy(&self.cuerpo).into_owned()
    }
    pub fn json(&self) -> Valor {
        leer(&self.texto()).unwrap_or_else(|e| panic!("{e}: {}", self.texto()))
    }
    /// Código del error en el cuerpo.
    pub fn error(&self) -> String {
        let j = self.json();
        let e = j.campo("error").and_then(|e| e.campo("codigo"));
        e.and_then(|c| c.texto()).unwrap_or_default().to_string()
    }
}

/// Cuerpo multipart con su tipo.
pub fn partes(v: &[(&str, &[u8])]) -> (String, Vec<u8>) {
    let sep = "separador-de-prueba-7f3a";
    let mut b = Vec::new();
    for (n, d) in v {
        b.extend_from_slice(
            format!("--{sep}\r\nContent-Disposition: form-data; name=\"{n}\"; filename=\"nombre-privado.png\"\r\n\r\n")
                .as_bytes(),
        );
        b.extend_from_slice(d);
        b.extend_from_slice(b"\r\n");
    }
    b.extend_from_slice(format!("--{sep}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={sep}"), b)
}

/// Abre la conexión y manda solo las cabeceras.
pub fn abrir(d: SocketAddr, metodo: &str, ruta: &str, cabeceras: &[(&str, &str)]) -> TcpStream {
    let mut s = TcpStream::connect(d).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(120))).unwrap();
    let mut t = format!("{metodo} {ruta} HTTP/1.1\r\nHost: prueba\r\nConnection: close\r\n");
    for (k, v) in cabeceras {
        t += &format!("{k}: {v}\r\n");
    }
    s.write_all((t + "\r\n").as_bytes()).unwrap();
    s
}

pub fn responder(mut s: TcpStream) -> Respuesta {
    let mut b = Vec::new();
    // Un rechazo temprano puede cerrar con datos sin leer: vale lo que alcanzó a llegar.
    let _ = s.read_to_end(&mut b);
    let corte = (b.windows(4).position(|w| w == b"\r\n\r\n")).expect("no llegó una respuesta");
    let cabeza = String::from_utf8(b[..corte].to_vec()).unwrap();
    let mut l = cabeza.split("\r\n");
    let codigo = l
        .next()
        .unwrap()
        .split(' ')
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let cabeceras = l
        .filter_map(|c| c.split_once(": "))
        .map(|(k, v)| (k.to_ascii_lowercase(), v.to_string()))
        .collect();
    Respuesta {
        codigo,
        cabeceras,
        cuerpo: b[corte + 4..].to_vec(),
    }
}

pub fn obtener(d: SocketAddr, ruta: &str, quien: Option<&str>) -> Respuesta {
    let a = quien.map(|q| format!("Bearer {}", acceso(q)));
    let h: Vec<_> = a.iter().map(|a| ("Authorization", a.as_str())).collect();
    responder(abrir(d, "GET", ruta, &h))
}

pub fn enviar(d: SocketAddr, ruta: &str, quien: &str, v: &[(&str, &[u8])]) -> Respuesta {
    let (tipo, cuerpo) = partes(v);
    enviar_cuerpo(
        d,
        ruta,
        &format!("Bearer {}", acceso(quien)),
        &tipo,
        &cuerpo,
    )
}

pub fn enviar_cuerpo(
    d: SocketAddr,
    ruta: &str,
    autorizacion: &str,
    tipo: &str,
    cuerpo: &[u8],
) -> Respuesta {
    let largo = cuerpo.len().to_string();
    let mut s = abrir(
        d,
        "POST",
        ruta,
        &[
            ("Authorization", autorizacion),
            ("Content-Type", tipo),
            ("Content-Length", &largo),
        ],
    );
    let _ = s.write_all(cuerpo);
    responder(s)
}

/// Compradores de una respuesta de detección.
pub fn compradores(r: &Respuesta) -> Vec<String> {
    assert_eq!(r.codigo, 200, "{}", r.texto());
    let j = r.json();
    let v = j.campo("compradores").unwrap().lista();
    v.iter().map(|t| t.texto().unwrap().to_string()).collect()
}
