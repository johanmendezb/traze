//! La CLI y el servicio dan lo mismo, byte a byte, con los mismos archivos y la misma llave.

mod comun;
#[path = "../../service/tests/comun/mod.rs"]
mod red;

use std::{net::SocketAddr, path::Path};

use comun::{texto, traze, Carpeta};
use traze_attacks::{aplicar_imagen, Ataque};
use traze_core::{respuesta::Detalle, rng::Rng, LlaveCliente};
use traze_service::{arrancar_en_hilo, clientes::Clientes, config::Config, registro::Registro};

fn servicio(llaves: &[&Path], detalle: Detalle) -> SocketAddr {
    let llaves: Vec<_> = (llaves.iter())
        .map(|r| LlaveCliente::desde_texto(&std::fs::read_to_string(r).unwrap()).unwrap())
        .collect();
    let t = red::archivo_de_clientes(&[("a", &llaves)]);
    let mut cfg = Config::con_clientes(Clientes::de_texto(&t).unwrap());
    cfg.detalle = detalle;
    arrancar_en_hilo(cfg, Registro::capturado().0)
}

#[test]
fn embed_da_los_mismos_bytes() {
    let c = Carpeta::nueva("igual-embed");
    let k = c.llave("a.key", 5, 61, 0o600);
    let d = servicio(&[&k], Detalle::Reducido);
    let png = c.original("o.png", 62);
    let jpg = c.ruta("o.jpg");
    image::open(&png).unwrap().save(&jpg).unwrap();
    type Caso<'a> = (&'a [&'a str], &'a [(&'a str, &'a str)]);
    let casos: [Caso; 5] = [
        (&[], &[]),
        (&["--visible", "ana 61"], &[("visible", "ana 61")]),
        (&["--metadatos"], &[("metadatos", "true")]),
        (
            &[
                "--visible",
                "Ñandú_7",
                "--posicion",
                "centro",
                "--metadatos",
            ],
            &[
                ("visible", "Ñandú_7"),
                ("posicion", "centro"),
                ("metadatos", "true"),
            ],
        ),
        (
            &["--metadatos", "--sin-invisible"],
            &[("metadatos", "true"), ("invisible", "false")],
        ),
    ];
    for (o, entrada) in [(&png, "png"), (&jpg, "jpeg")] {
        let original = std::fs::read(o).unwrap();
        for salida in ["png", "jpeg", "webp"] {
            for (i, (opciones, campos)) in casos.iter().enumerate() {
                if salida == "webp" && opciones.contains(&"--metadatos") {
                    continue;
                }
                let m = c.ruta(&format!("{entrada}-{i}.{salida}"));
                let mut args: Vec<&dyn AsRef<Path>> = vec![&"embed", o, &m, &"--llave", &k];
                args.extend([&"--token" as &dyn AsRef<Path>, &"61"]);
                args.extend(opciones.iter().map(|x| x as &dyn AsRef<Path>));
                let r = traze(&args, None);
                assert!(r.status.success(), "{}", texto(&r));
                let mut v = vec![("archivo", original.as_slice()), ("token", b"61")];
                v.extend(campos.iter().map(|(n, t)| (*n, t.as_bytes())));
                // Sin formato, el servicio conserva el de la entrada.
                if salida != entrada {
                    v.push(("formato", salida.as_bytes()));
                }
                let h = red::enviar(d, "/v1/embed", "a", &v);
                assert_eq!(h.codigo, 200, "{}", h.texto());
                let id = h.cabecera("x-traze-contenido").unwrap();
                assert!(texto(&r).contains(id));
                let cli = std::fs::read(&m).unwrap();
                assert!(cli == h.cuerpo, "{entrada} a {salida}, caso {i}");
            }
        }
    }
}

/// Medio sintético, marca con la CLI, ataque y detección por HTTP, contra la misma detección en la CLI.
#[test]
fn detect_da_los_mismos_bytes_de_punta_a_punta() {
    let c = Carpeta::nueva("igual-detect");
    let vieja = c.llave("v.key", 1, 71, 0o600);
    let activa = c.llave("a.key", 2, 72, 0o600);
    let (o, m) = (c.original("o.png", 73), c.ruta("m.png"));
    let r = traze(
        &[
            &"embed",
            &o,
            &m,
            &"--token",
            &"402",
            &"--llave",
            &vieja,
            &"--visible",
            &"luz_402",
        ],
        None,
    );
    let id = texto(&r)
        .split("contenido: ")
        .nth(1)
        .unwrap()
        .trim()
        .to_string();
    let ataque = Ataque::Cadena(vec![
        Ataque::Recorte { fraccion: 0.2 },
        Ataque::Jpeg { calidad: 80 },
    ]);
    let s = c.ruta("s.png");
    let marcada = image::open(&m).unwrap().to_rgb8();
    aplicar_imagen(&marcada, &ataque, &mut Rng::con_semilla(74))
        .save(&s)
        .unwrap();
    for detalle in [Detalle::Reducido, Detalle::Completo] {
        let d = servicio(&[&activa, &vieja], detalle);
        for (copia, codigo) in [(&s, 0), (&o, 1)] {
            for informado in [true, false] {
                let contra: [&dyn AsRef<Path>; 2] = if informado {
                    [&"--original", &o]
                } else {
                    [&"--contenido", &id]
                };
                let mut args: Vec<&dyn AsRef<Path>> = vec![&"detect", copia];
                args.extend(contra);
                args.extend([&"--llave" as &dyn AsRef<Path>, &activa, &"--llave", &vieja]);
                args.extend([&"--formato" as &dyn AsRef<Path>, &"json"]);
                if detalle == Detalle::Completo {
                    args.push(&"--puntaje");
                }
                let cli = traze(&args, None);
                assert_eq!(cli.status.code(), Some(codigo), "{}", texto(&cli));
                let (copia, original) = (std::fs::read(copia).unwrap(), std::fs::read(&o).unwrap());
                let contra = if informado {
                    ("original", original.as_slice())
                } else {
                    ("contenido", id.as_bytes())
                };
                let h = red::enviar(d, "/v1/detect", "a", &[("sospechosa", &copia), contra]);
                assert_eq!(h.codigo, 200);
                assert_eq!(h.texto(), String::from_utf8(cli.stdout).unwrap());
                let esperado: &[&str] = if codigo == 0 { &["402"] } else { &[] };
                assert_eq!(red::compradores(&h), esperado);
            }
        }
    }
}
