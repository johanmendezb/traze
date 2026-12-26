//! El servicio de punta a punta, en un puerto local.

mod comun;

use std::{
    io::Write,
    net::SocketAddr,
    time::{Duration, Instant},
};

use comun::*;
use traze_core::{respuesta::Detalle, IdContenido, LlaveCliente};
use traze_service::{arrancar_en_hilo, clientes::Clientes, config::Config, registro::Registro};

fn config(v: &[(&str, &[LlaveCliente])]) -> Config {
    Config::con_clientes(Clientes::de_texto(&archivo_de_clientes(v)).unwrap())
}

fn servicio(cfg: Config) -> SocketAddr {
    arrancar_en_hilo(cfg, Registro::capturado().0)
}

fn dos_clientes() -> Config {
    config(&[("a", &[llave(1, 1)]), ("b", &[llave(1, 2)])])
}

/// PNG que declara `w x h` y no trae píxeles.
fn png_mentiroso(w: u32, h: u32) -> Vec<u8> {
    let mut b = imagen(1, 16, 16);
    b[16..20].copy_from_slice(&w.to_be_bytes());
    b[20..24].copy_from_slice(&h.to_be_bytes());
    let crc = !b[12..29].iter().fold(!0u32, |c, b| {
        (0..8).fold(c ^ *b as u32, |c, _| {
            (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg())
        })
    });
    b[29..33].copy_from_slice(&crc.to_be_bytes());
    b
}

#[test]
fn salud_rutas_y_metodos() {
    let d = servicio(dos_clientes());
    let r = obtener(d, "/salud", None);
    assert_eq!(r.codigo, 200);
    assert_eq!(r.json().campo("estado").unwrap().texto(), Some("ok"));
    assert_eq!(r.cabecera("x-peticion-id").unwrap().len(), 16);
    let r = obtener(d, "/nada", None);
    assert_eq!((r.codigo, r.error().as_str()), (404, "ruta_desconocida"));
    let r = obtener(d, "/v1/embed", Some("a"));
    assert_eq!((r.codigo, r.error().as_str()), (405, "metodo_no_admitido"));
}

#[test]
fn acceso_valido_invalido_y_ausente() {
    let d = servicio(dos_clientes());
    let o = imagen(1, 256, 256);
    let (tipo, cuerpo) = partes(&[("archivo", &o), ("token", b"5")]);
    let bueno = acceso("a");
    for (autorizacion, codigo) in [
        (format!("Bearer {bueno}"), 200),
        (format!("Bearer {bueno}0"), 401),
        (format!("Bearer {}", &bueno[1..]), 401),
        (format!("Basic {bueno}"), 401),
        (format!("Bearer {}", acceso("operador")), 401),
        ("Bearer ".into(), 401),
    ] {
        let r = enviar_cuerpo(d, "/v1/embed", &autorizacion, &tipo, &cuerpo);
        assert_eq!(r.codigo, codigo);
        if codigo == 401 {
            assert_eq!(r.error(), "sin_acceso");
            assert_eq!(r.cabecera("www-authenticate"), Some("Bearer"));
        }
    }
    assert_eq!(responder(abrir(d, "POST", "/v1/detect", &[])).codigo, 401);
    // Las métricas son del operador.
    assert_eq!(obtener(d, "/metricas", None).codigo, 401);
    assert_eq!(obtener(d, "/metricas", Some("a")).codigo, 401);
    let r = obtener(d, "/metricas", Some("operador"));
    assert_eq!(r.codigo, 200);
    let t = r.texto();
    assert!(
        t.contains("traze_peticiones_total{ruta=\"embed\",codigo=\"200\"} 1"),
        "{t}"
    );
    assert!(
        t.contains("traze_peticiones_total{ruta=\"embed\",codigo=\"401\"} 5"),
        "{t}"
    );
}

#[test]
fn sin_llaves_arranca_y_rechaza() {
    let d = servicio(Config::con_clientes(Clientes::default()));
    assert_eq!(obtener(d, "/salud", None).codigo, 200);
    let r = enviar(d, "/v1/embed", "a", &[("archivo", b"x"), ("token", b"1")]);
    assert_eq!(r.codigo, 401);
    assert_eq!(obtener(d, "/metricas", Some("operador")).codigo, 401);
}

/// Dos clientes a la vez, cada uno con el mismo original y el mismo identificador de llave.
#[test]
fn un_cliente_no_detecta_con_la_llave_de_otro() {
    let d = servicio(dos_clientes());
    let o = imagen(7, 400, 320);
    let c = IdContenido::de_bytes(&o).a_hex();
    std::thread::scope(|s| {
        for (yo, otro, token) in [("a", "b", "10"), ("b", "a", "900")] {
            let (o, c) = (&o, &c);
            s.spawn(move || {
                let m = enviar(
                    d,
                    "/v1/embed",
                    yo,
                    &[("archivo", o), ("token", token.as_bytes())],
                );
                assert_eq!(m.codigo, 200, "{}", m.texto());
                assert_eq!(m.cabecera("x-traze-contenido"), Some(c.as_str()));
                assert_eq!(m.cabecera("content-type"), Some("image/png"));
                for contra in [("original", o.as_slice()), ("contenido", c.as_bytes())] {
                    let v = [("sospechosa", m.cuerpo.as_slice()), contra];
                    assert_eq!(compradores(&enviar(d, "/v1/detect", yo, &v)), [token]);
                    assert!(compradores(&enviar(d, "/v1/detect", otro, &v)).is_empty());
                }
            });
        }
    });
}

#[test]
fn rotacion_de_llaves() {
    let (vieja, nueva) = (llave(1, 1), llave(2, 9));
    let antes = servicio(config(&[("a", std::slice::from_ref(&vieja))]));
    let despues = servicio(config(&[("a", &[nueva, vieja])]));
    let o = imagen(8, 400, 320);
    let v = [("archivo", o.as_slice()), ("token", b"77")];
    let m1 = enviar(antes, "/v1/embed", "a", &v).cuerpo;
    let m2 = enviar(despues, "/v1/embed", "a", &v).cuerpo;
    assert!(m1 != m2);
    let ver = |d, m: &[u8]| {
        compradores(&enviar(
            d,
            "/v1/detect",
            "a",
            &[("sospechosa", m), ("original", &o)],
        ))
    };
    assert_eq!(ver(despues, &m1), ["77"]);
    assert_eq!(ver(despues, &m2), ["77"]);
    // La activa es la que marca: el servicio de antes no conoce la nueva.
    assert!(ver(antes, &m2).is_empty());
}

#[test]
fn pedidos_mal_hechos() {
    let mut cfg = dos_clientes();
    cfg.contenidos = 2;
    let d = servicio(cfg);
    let o = imagen(1, 256, 256);
    let o = o.as_slice();
    let c = "ab".repeat(32);
    let c = c.as_bytes();
    let largo = vec![b'a'; 2000];
    let chica = imagen(1, 12, 12);
    let falla = |ruta: &str, v: &[(&str, &[u8])], codigo: u16, error: &str| {
        let r = enviar(d, ruta, "a", v);
        assert_eq!(
            (r.codigo, r.error().as_str()),
            (codigo, error),
            "{}",
            r.texto()
        );
        assert!(r.cabecera("x-peticion-id").is_some());
    };
    let (e, t) = ("/v1/embed", "/v1/detect");
    let mal = "pedido_invalido";
    falla(e, &[("archivo", o)], 400, mal);
    falla(e, &[("token", b"1")], 400, mal);
    falla(e, &[("archivo", o), ("token", b"1024")], 400, mal);
    falla(
        e,
        &[("archivo", o), ("token", b"1"), ("token", b"2")],
        400,
        mal,
    );
    falla(
        e,
        &[("archivo", o), ("token", b"1"), ("visibel", b"ana")],
        400,
        mal,
    );
    falla(
        e,
        &[("archivo", o), ("token", b"1"), ("visible", &largo)],
        400,
        mal,
    );
    falla(
        e,
        &[("archivo", o), ("token", b"1"), ("metadatos", b"si")],
        400,
        mal,
    );
    falla(
        e,
        &[("archivo", &chica), ("token", b"1"), ("visible", b"ana")],
        400,
        mal,
    );
    falla(
        e,
        &[("archivo", b"hola"), ("token", b"1")],
        415,
        "formato_no_admitido",
    );
    falla(
        e,
        &[("archivo", b"YUV4MPEG2 W8 H8\n"), ("token", b"1")],
        415,
        "video_no_admitido",
    );
    falla(
        e,
        &[("archivo", &o[..40]), ("token", b"1")],
        400,
        "imagen_invalida",
    );
    let webp = [
        ("archivo", o),
        ("token", b"1"),
        ("metadatos", b"true"),
        ("formato", b"webp"),
    ];
    falla(e, &webp, 415, "formato_no_admitido");
    falla(t, &[("sospechosa", o)], 400, mal);
    falla(
        t,
        &[("sospechosa", o), ("original", o), ("contenido", c)],
        400,
        mal,
    );
    falla(t, &[("sospechosa", o), ("contenido", b"abc")], 400, mal);
    falla(
        t,
        &[
            ("sospechosa", o),
            ("contenido", c),
            ("contenido", c),
            ("contenido", c),
        ],
        400,
        mal,
    );

    let a = format!("Bearer {}", acceso("a"));
    let r = enviar_cuerpo(d, e, &a, "application/json", b"{}");
    assert_eq!((r.codigo, r.error().as_str()), (415, "tipo_no_admitido"));
    let r = enviar_cuerpo(d, e, &a, "multipart/form-data", b"x");
    assert_eq!((r.codigo, r.error().as_str()), (400, mal));
    let r = enviar_cuerpo(d, e, &a, "multipart/form-data; boundary=z", b"basura");
    assert_eq!((r.codigo, r.error().as_str()), (400, mal));
}

/// El mejor de cinco: mide el código y no la carga de la máquina.
fn mejor_de_cinco(f: impl Fn()) -> Duration {
    (0..5)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed()
        })
        .min()
        .unwrap()
}

#[test]
fn rechaza_gigantes_en_menos_de_100_ms() {
    let d = servicio(dos_clientes());
    let a = format!("Bearer {}", acceso("a"));
    let tipo = partes(&[]).0;
    let giga = (1u64 << 30).to_string();
    let t = mejor_de_cinco(|| {
        let h = [
            ("Authorization", a.as_str()),
            ("Content-Type", &tipo),
            ("Content-Length", &giga),
        ];
        let r = responder(abrir(d, "POST", "/v1/embed", &h));
        assert_eq!((r.codigo, r.error().as_str()), (413, "cuerpo_grande"));
    });
    println!("1 GB anunciado: {t:?}");
    assert!(t.as_millis() < 100, "{t:?}");
    let png = png_mentiroso(50_000, 50_000);
    for (ruta, v) in [
        ("/v1/embed", [("archivo", png.as_slice()), ("token", b"1")]),
        ("/v1/detect", [("sospechosa", &png), ("original", &png)]),
    ] {
        let t = mejor_de_cinco(|| {
            let r = enviar(d, ruta, "a", &v);
            assert_eq!((r.codigo, r.error().as_str()), (413, "fuera_de_limites"));
        });
        println!("50.000x50.000 en {ruta}: {t:?}");
        assert!(t.as_millis() < 100, "{t:?}");
    }
}

/// Sin Content-Length se corta al pasar del máximo.
#[test]
fn cuerpo_por_trozos_sin_tamano() {
    let mut cfg = dos_clientes();
    cfg.limites.bytes = 1 << 20;
    let d = servicio(cfg);
    let a = format!("Bearer {}", acceso("a"));
    let (tipo, cuerpo) = partes(&[("archivo", &vec![0; 3 << 20])]);
    let h = [
        ("Authorization", a.as_str()),
        ("Content-Type", &tipo),
        ("Transfer-Encoding", "chunked"),
    ];
    let mut s = abrir(d, "POST", "/v1/embed", &h);
    for c in cuerpo.chunks(1 << 16) {
        let mut b = format!("{:x}\r\n", c.len()).into_bytes();
        b.extend_from_slice(c);
        b.extend_from_slice(b"\r\n");
        if s.write_all(&b).is_err() {
            break;
        }
        // Que el rechazo alcance a llegar antes de que el cierre lo descarte.
        std::thread::sleep(Duration::from_millis(2));
    }
    let r = responder(s);
    assert_eq!((r.codigo, r.error().as_str()), (413, "cuerpo_grande"));
}

/// Peticiones que anuncian un cuerpo y no lo mandan ocupan su lugar.
fn a_medias(d: SocketAddr, quien: &str, bytes: u64) -> std::net::TcpStream {
    let (a, n) = (format!("Bearer {}", acceso(quien)), bytes.to_string());
    let tipo = partes(&[]).0;
    let h = [
        ("Authorization", a.as_str()),
        ("Content-Type", &tipo),
        ("Content-Length", &n),
    ];
    abrir(d, "POST", "/v1/embed", &h)
}

fn dentro(d: SocketAddr) -> String {
    let t = obtener(d, "/metricas", Some("operador")).texto();
    let l = t
        .lines()
        .find(|l| l.starts_with("traze_peticiones_dentro "));
    l.unwrap().rsplit(' ').next().unwrap().to_string()
}

/// Espera hasta 3 min a que se cumpla.
fn hasta(que: &str, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed().as_secs() < 180, "no llegó a pasar: {que}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn la_peticion_51_recibe_429() {
    let mut cfg = dos_clientes();
    cfg.por_cliente = 30;
    let d = servicio(cfg);
    let o = imagen(1, 256, 256);
    let v = [("archivo", o.as_slice()), ("token", b"1")];
    let mut abiertas: Vec<_> = (0..30).map(|_| a_medias(d, "a", 1000)).collect();
    hasta("30 dentro", || dentro(d) == "30");
    // La 31 del cliente no entra, y el otro cliente sigue.
    let r = enviar(d, "/v1/embed", "a", &v);
    assert_eq!(
        (r.codigo, r.error().as_str()),
        (429, "demasiadas_peticiones")
    );
    assert!(r.cabecera("retry-after").is_some());
    assert_eq!(enviar(d, "/v1/embed", "b", &v).codigo, 200);
    hasta("de vuelta a 30", || dentro(d) == "30");
    abiertas.extend((0..20).map(|_| a_medias(d, "b", 1000)));
    hasta("50 dentro", || dentro(d) == "50");
    let r = enviar(d, "/v1/embed", "b", &v);
    assert_eq!((r.codigo, r.error().as_str()), (429, "servicio_lleno"));
    // Al irse liberan su lugar.
    drop(abiertas);
    hasta("ninguna dentro", || dentro(d) == "0");
    assert_eq!(enviar(d, "/v1/embed", "a", &v).codigo, 200);
}

#[test]
fn un_cliente_no_agota_la_memoria_de_los_demas() {
    let d = servicio(dos_clientes());
    let max = 256 << 20;
    let _dos = [a_medias(d, "a", max), a_medias(d, "a", max)];
    hasta("2 dentro", || dentro(d) == "2");
    assert_eq!(responder(a_medias(d, "a", 1000)).codigo, 429);
    let o = imagen(1, 256, 256);
    let v = [("archivo", o.as_slice()), ("token", b"1")];
    assert_eq!(enviar(d, "/v1/embed", "b", &v).codigo, 200);
}

#[test]
fn subida_lenta() {
    let mut cfg = dos_clientes();
    cfg.tiempo = Duration::from_millis(200);
    let d = servicio(cfg);
    let r = responder(a_medias(d, "a", 1000));
    assert_eq!((r.codigo, r.error().as_str()), (408, "subida_lenta"));
    assert_eq!(dentro(d), "0");
}

/// Un cálculo largo se corta con 503, el servicio sigue respondiendo y el cálculo conserva su turno y su
/// lugar hasta que termina.
#[test]
fn calculo_que_sigue_tras_el_corte() {
    let mut cfg = config(&[("a", &[llave(1, 1)]), ("b", &[llave(1, 2)])]);
    cfg.tiempo = Duration::from_secs(1);
    cfg.concurrencia = 1;
    cfg.contenidos = 10_000;
    cfg.cupo = 1;
    let (registro, lineas) = Registro::capturado();
    let d = arrancar_en_hilo(cfg, registro);
    let limpia = imagen(3, 900, 900);
    // Muchos contenidos hacen lenta una detección ciega.
    let ids: Vec<String> = (0..300u32)
        .map(|i| IdContenido::de_bytes(&i.to_le_bytes()).a_hex())
        .collect();
    let mut v = vec![("sospechosa", limpia.as_slice())];
    v.extend(ids.iter().map(|c| ("contenido", c.as_bytes())));
    let t = Instant::now();
    let r = enviar(d, "/v1/detect", "a", &v);
    assert_eq!((r.codigo, r.error().as_str()), (503, "tiempo_agotado"));
    println!("corte de 1 s a los {:?}", t.elapsed());
    assert!(r.cabecera("retry-after").is_some());
    // El runtime está libre y el cálculo sigue contando.
    assert_eq!(obtener(d, "/salud", None).codigo, 200);
    let t = obtener(d, "/metricas", Some("operador")).texto();
    for l in [
        "traze_calculos_activos 1",
        "traze_peticiones_dentro 1",
        "traze_calculos_abandonados_total 1",
    ] {
        assert!(t.contains(l), "falta {l} en\n{t}");
    }
    // Su turno está ocupado: otra petición espera y también se corta, sin calcular.
    let o = imagen(1, 256, 256);
    let e = [("archivo", o.as_slice()), ("token", b"1")];
    assert_eq!(enviar(d, "/v1/embed", "b", &e).codigo, 503);
    // La detección cortada gastó cupo.
    let r = enviar(
        d,
        "/v1/detect",
        "a",
        &[("sospechosa", &o), ("original", &o)],
    );
    assert_eq!((r.codigo, r.error().as_str()), (429, "sin_cupo"));
    hasta("termina el cálculo", || dentro(d) == "0");
    let l = lineas.lock().unwrap().concat();
    assert!(l.contains("\"evento\":\"calculo_abandonado\""), "{l}");
    hasta("vuelve a servir", || {
        enviar(d, "/v1/embed", "b", &e).codigo == 200
    });
}

/// Con el nivel depuración cada detección anota sus tiempos, y sin él no. Nunca el token, la llave ni el
/// puntaje.
#[test]
fn tiempos_por_etapa_solo_en_depuracion() {
    for depuracion in [false, true] {
        let mut cfg = dos_clientes();
        cfg.depuracion = depuracion;
        cfg.detalle = Detalle::Completo;
        let (registro, lineas) = Registro::capturado();
        let d = arrancar_en_hilo(cfg, registro);
        let o = imagen(1, 256, 256);
        let e = [("archivo", o.as_slice()), ("token", b"731")];
        let marcada = enviar(d, "/v1/embed", "a", &e);
        assert_eq!(marcada.codigo, 200);
        let v = [
            ("sospechosa", marcada.cuerpo.as_slice()),
            ("original", o.as_slice()),
        ];
        assert_eq!(compradores(&enviar(d, "/v1/detect", "a", &v)), ["731"]);
        hasta("termina", || dentro(d) == "0");
        let l = lineas.lock().unwrap().clone();
        let etapas: Vec<&String> = (l.iter())
            .filter(|l| l.contains("\"evento\":\"etapas\""))
            .collect();
        assert_eq!(etapas.len(), usize::from(depuracion), "{l:?}");
        if let Some(linea) = etapas.first() {
            let j = traze_core::json::leer(linea).unwrap();
            assert_eq!(j.campo("nivel").unwrap().texto(), Some("depuracion"));
            // La lista de campos es cerrada: así no se cuela el token, la llave ni el puntaje.
            let traze_core::json::Valor::Objeto(campos) = j else {
                panic!("{linea}");
            };
            let nombres: Vec<&str> = campos.iter().map(|c| c.0.as_str()).collect();
            assert_eq!(
                nombres,
                [
                    "ts_ms",
                    "nivel",
                    "evento",
                    "peticion_id",
                    "decodificar_ms",
                    "alinear_ms",
                    "detectar_ms"
                ]
            );
        }
    }
}

#[test]
fn cupo_de_detecciones_por_cliente() {
    let mut cfg = dos_clientes();
    cfg.cupo = 2;
    let d = servicio(cfg);
    let o = imagen(1, 256, 256);
    let v = [("sospechosa", o.as_slice()), ("original", o.as_slice())];
    // Lo que no llega a calcular no gasta cupo.
    assert_eq!(enviar(d, "/v1/detect", "a", &v[..1]).codigo, 400);
    for _ in 0..2 {
        assert!(compradores(&enviar(d, "/v1/detect", "a", &v)).is_empty());
    }
    let r = enviar(d, "/v1/detect", "a", &v);
    assert_eq!((r.codigo, r.error().as_str()), (429, "sin_cupo"));
    let falta: u64 = r.cabecera("retry-after").unwrap().parse().unwrap();
    assert!((86_000..=86_401).contains(&falta), "{falta}");
    // Marcar no gasta cupo y el otro cliente tiene el suyo.
    let e = [("archivo", o.as_slice()), ("token", b"1")];
    assert_eq!(enviar(d, "/v1/embed", "a", &e).codigo, 200);
    assert!(compradores(&enviar(d, "/v1/detect", "b", &v)).is_empty());
}

#[test]
fn el_puntaje_solo_sale_si_el_operador_lo_pide() {
    let o = imagen(4, 400, 320);
    let m = |d| enviar(d, "/v1/embed", "a", &[("archivo", &o), ("token", b"33")]).cuerpo;
    for detalle in [Detalle::Reducido, Detalle::Completo] {
        let mut cfg = dos_clientes();
        cfg.detalle = detalle;
        let d = servicio(cfg);
        let marcada = m(d);
        for s in [&marcada, &o] {
            let r = enviar(d, "/v1/detect", "a", &[("sospechosa", s), ("original", &o)]);
            let t = r.texto();
            for n in ["puntaje", "umbral"] {
                assert_eq!(t.contains(n), detalle == Detalle::Completo, "{t}");
            }
            assert!(!r.cabeceras.iter().any(|(k, _)| k.contains("puntaje")));
        }
    }
}
