//! El binario real: arranque, memoria y todo lo que escribe en stderr.
#![cfg(unix)]

mod comun;

use std::{
    io::{BufRead, BufReader},
    net::SocketAddr,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
};

use comun::*;
use traze_core::{json::leer, sha256::hex, IdContenido};

struct Servicio {
    proceso: Child,
    direccion: SocketAddr,
    lineas: Arc<Mutex<Vec<String>>>,
    lector: Option<std::thread::JoinHandle<()>>,
}

fn orden() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_traze-service"));
    c.env_clear().env("TRAZE_DIRECCION", "127.0.0.1:0");
    c.stderr(Stdio::piped());
    c
}

impl Servicio {
    fn nuevo(clientes: Option<&PathBuf>) -> Self {
        let mut c = orden();
        if let Some(r) = clientes {
            c.env("TRAZE_CLIENTES", r);
        }
        let mut proceso = c.spawn().unwrap();
        let mut e = BufReader::new(proceso.stderr.take().unwrap());
        let mut primera = String::new();
        e.read_line(&mut primera).unwrap();
        let direccion = leer(&primera).unwrap_or_else(|m| panic!("{m}: {primera}"));
        let direccion = direccion.campo("direccion").unwrap().texto().unwrap();
        let lineas = Arc::new(Mutex::new(vec![primera.clone()]));
        let copia = lineas.clone();
        let lector = std::thread::spawn(move || {
            for l in e.lines().map_while(Result::ok) {
                copia.lock().unwrap().push(l);
            }
        });
        Self {
            direccion: direccion.parse().unwrap(),
            proceso,
            lineas,
            lector: Some(lector),
        }
    }

    /// Memoria residente en KB.
    fn memoria(&self) -> u64 {
        let pid = self.proceso.id().to_string();
        let o = Command::new("ps")
            .args(["-o", "rss=", "-p", &pid])
            .output()
            .unwrap();
        String::from_utf8(o.stdout).unwrap().trim().parse().unwrap()
    }

    /// Lo detiene y devuelve todo lo que escribió.
    fn terminar(mut self) -> Vec<String> {
        self.proceso.kill().unwrap();
        self.lector.take().unwrap().join().unwrap();
        std::mem::take(&mut self.lineas.lock().unwrap())
    }
}

impl Drop for Servicio {
    fn drop(&mut self) {
        let _ = self.proceso.kill();
        let _ = self.proceso.wait();
    }
}

fn archivo(nombre: &str, texto: &str, permisos: u32) -> PathBuf {
    let p = std::env::temp_dir().join(format!("traze-{nombre}-{}", std::process::id()));
    std::fs::write(&p, texto).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(permisos)).unwrap();
    p
}

/// Una corrida con éxitos y errores: cada línea es JSON con campos conocidos y ninguna trae secretos.
#[test]
fn los_logs_no_traen_llaves_accesos_ni_tokens() {
    let k = llave(7, 70);
    let secreto = k.a_texto();
    let hex_llave = secreto.trim().rsplit(':').next().unwrap().to_string();
    let r = archivo("logs", &archivo_de_clientes(&[("tienda", &[k])]), 0o600);
    let s = Servicio::nuevo(Some(&r));
    std::fs::remove_file(&r).unwrap();
    let d = s.direccion;
    let o = imagen(1, 300, 300);
    let c = IdContenido::de_bytes(&o).a_hex();
    // Un índice que no se confunde con otro número del log va entre comillas en la búsqueda.
    let v = [
        ("archivo", o.as_slice()),
        ("token", b"0973"),
        ("visible", b"comprador_secreto"),
        ("metadatos", b"true"),
    ];
    let m = enviar(d, "/v1/embed", "tienda", &v);
    assert_eq!(m.codigo, 200, "{}", m.texto());
    let v = [
        ("sospechosa", m.cuerpo.as_slice()),
        ("contenido", c.as_bytes()),
    ];
    assert_eq!(compradores(&enviar(d, "/v1/detect", "tienda", &v)), ["973"]);
    // Errores, con valores que un log descuidado repetiría.
    let v = [("archivo", o.as_slice()), ("token", b"token_malo_0973")];
    assert_eq!(enviar(d, "/v1/embed", "tienda", &v).codigo, 400);
    assert_eq!(enviar(d, "/v1/embed", "intruso", &v).codigo, 401);
    assert_eq!(
        enviar(d, "/v1/embed", "tienda", &[("campo_raro_0973", b"1")]).codigo,
        400
    );
    assert_eq!(obtener(d, "/ruta_con_0973?token=0973", None).codigo, 404);

    let lineas = s.terminar();
    assert_eq!(lineas.len(), 7, "{lineas:#?}");
    let permitidos = [
        "ts_ms",
        "nivel",
        "evento",
        "direccion",
        "clientes",
        "muestra_puntaje",
        "peticion_id",
        "ruta",
        "codigo",
        "duracion_ms",
        "cliente",
        "error",
        "bytes",
        "espera_ms",
        "calculo_ms",
    ];
    for l in &lineas {
        let traze_core::json::Valor::Objeto(c) = leer(l).unwrap() else {
            panic!("{l}")
        };
        for (n, _) in &c {
            assert!(
                permitidos.contains(&n.as_str()),
                "campo fuera de la lista: {n}"
            );
        }
    }
    let todo = lineas.concat().to_lowercase();
    assert!(todo.contains("\"cliente\":\"tienda\""));
    let huella = |n: &str| hex(&traze_core::sha256::sha256(acceso(n).as_bytes()));
    for prohibido in [
        hex_llave.as_str(),
        &hex_llave[..16],
        &acceso("tienda"),
        &acceso("intruso"),
        &huella("tienda"),
        &c,
        "0973",
        "\"973\"",
        "secreto",
        "privado",
        "campo_raro",
        "token",
    ] {
        assert!(!todo.contains(prohibido), "{prohibido} salió en\n{todo}");
    }
}

/// Los rechazos por tamaño no reservan lo que la petición promete.
#[test]
fn rechazar_gigantes_no_gasta_memoria() {
    let r = archivo(
        "memoria",
        &archivo_de_clientes(&[("a", &[llave(1, 1)])]),
        0o600,
    );
    let s = Servicio::nuevo(Some(&r));
    std::fs::remove_file(&r).unwrap();
    let d = s.direccion;
    let (tipo, a) = (partes(&[]).0, format!("Bearer {}", acceso("a")));
    let mut png = imagen(1, 16, 16);
    png[16..20].copy_from_slice(&50_000u32.to_be_bytes());
    png[20..24].copy_from_slice(&50_000u32.to_be_bytes());
    let crc = !png[12..29].iter().fold(!0u32, |c, b| {
        (0..8).fold(c ^ *b as u32, |c, _| {
            (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg())
        })
    });
    png[29..33].copy_from_slice(&crc.to_be_bytes());
    let antes = s.memoria();
    for _ in 0..20 {
        let h = [
            ("Authorization", a.as_str()),
            ("Content-Type", &tipo),
            ("Content-Length", "1073741824"),
        ];
        assert_eq!(responder(abrir(d, "POST", "/v1/detect", &h)).codigo, 413);
        let v = [("archivo", png.as_slice()), ("token", b"1")];
        assert_eq!(enviar(d, "/v1/embed", "a", &v).codigo, 413);
    }
    let subio = s.memoria().saturating_sub(antes);
    println!("memoria tras 40 rechazos: subió {subio} KB");
    assert!(subio < 32 << 10, "{subio} KB");
}

#[test]
fn arranca_sin_llaves_y_no_arranca_con_un_archivo_malo() {
    let s = Servicio::nuevo(None);
    assert_eq!(obtener(s.direccion, "/salud", None).codigo, 200);
    let v = [("archivo", b"x".as_slice()), ("token", b"1")];
    assert_eq!(enviar(s.direccion, "/v1/embed", "a", &v).codigo, 401);
    assert!(s.terminar()[0].contains("\"nivel\":\"aviso\""));

    let bueno = archivo_de_clientes(&[("a", &[llave(1, 1)])]);
    let secreto = llave(1, 1).a_texto();
    for (texto, permisos, que) in [
        (bueno.clone(), 0o644, "permisos"),
        (
            bueno.replace("llave activa", "llave actva"),
            0o600,
            "línea 4",
        ),
    ] {
        let r = archivo("malo", &texto, permisos);
        let o = orden().env("TRAZE_CLIENTES", &r).output().unwrap();
        std::fs::remove_file(&r).unwrap();
        let t = String::from_utf8(o.stderr).unwrap();
        assert_eq!(o.status.code(), Some(2), "{t}");
        assert!(t.contains(que) && !t.contains(secreto.trim()), "{t}");
    }
}
