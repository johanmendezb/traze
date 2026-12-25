//! Capas, salida JSON, códigos de salida, `keygen` e `inspect`, ejecutando el binario.

mod comun;

use std::path::Path;
use std::process::Output;

use comun::{texto, traze, Carpeta};
use traze_core::{
    json::{leer, validar, Valor},
    LlaveCliente,
};

fn json(r: &Output) -> Valor {
    let t = String::from_utf8(r.stdout.clone()).unwrap();
    leer(&t).unwrap_or_else(|e| panic!("{e}: {}", texto(r)))
}

#[test]
fn json_y_codigos_de_salida() {
    let c = Carpeta::nueva("json");
    let k = c.llave("a.key", 4, 41, 0o600);
    let (o, m) = (c.original("o.png", 42), c.ruta("m \"rara\".png"));
    let r = traze(
        &[
            &"embed",
            &o,
            &m,
            &"--token",
            &"77",
            &"--llave",
            &k,
            &"--formato",
            &"json",
        ],
        None,
    );
    assert_eq!(r.status.code(), Some(0), "{}", texto(&r));
    let j = json(&r);
    assert_eq!(j.campo("salida").unwrap().texto(), m.to_str());
    let id = j.campo("contenido").unwrap().texto().unwrap().to_string();

    let esquema = leer(include_str!("../../../docs/tecnico/esquema-deteccion.json")).unwrap();
    for (s, token, codigo) in [(&m, Some("77"), 0), (&o, None, 1)] {
        for completo in [false, true] {
            let mut args: Vec<&dyn AsRef<Path>> = vec![&"detect", s, &"--llave", &k];
            args.extend([
                &"--contenido" as &dyn AsRef<Path>,
                &id,
                &"--formato",
                &"json",
            ]);
            if completo {
                args.push(&"--puntaje");
            }
            let r = traze(&args, None);
            assert_eq!(r.status.code(), Some(codigo), "{}", texto(&r));
            let j = json(&r);
            validar(&j, &esquema).unwrap();
            let v = j.campo("compradores").unwrap().lista();
            assert_eq!(v.first().and_then(|t| t.texto()), token);
            assert_eq!(j.campo("umbral").is_some(), completo);
            assert_eq!(texto(&r).contains("puntaje"), completo);
        }
    }
    let codigo = |args: &[&dyn AsRef<Path>], n: i32| {
        let r = traze(args, None);
        assert_eq!(r.status.code(), Some(n), "{}", texto(&r));
    };
    // Entrada o argumentos inválidos.
    codigo(
        &[
            &"detect",
            &c.ruta("no.png"),
            &"--contenido",
            &id,
            &"--llave",
            &k,
        ],
        2,
    );
    codigo(
        &[
            &"detect",
            &m,
            &"--contenido",
            &id,
            &"--llave",
            &k,
            &"--puntaje",
        ],
        2,
    );
    codigo(&[&"nada"], 2);
    codigo(
        &[
            &"embed",
            &o,
            &c.ruta("m.gif"),
            &"--token",
            &"1",
            &"--llave",
            &k,
        ],
        2,
    );
    // No se pudo escribir.
    codigo(
        &[
            &"embed",
            &o,
            &c.ruta("no/m.png"),
            &"--token",
            &"1",
            &"--llave",
            &k,
        ],
        3,
    );
}

#[test]
fn capas_e_inspect() {
    let c = Carpeta::nueva("capas");
    let k = c.llave("a.key", 9, 51, 0o600);
    let otra = c.llave("b.key", 9, 52, 0o600);
    let (o, m) = (c.original("o.png", 53), c.ruta("m.jpg"));
    let r = traze(
        &[
            &"embed",
            &o,
            &m,
            &"--token",
            &"613",
            &"--llave",
            &k,
            &"--visible",
            &"ana_613",
            &"--posicion",
            &"arriba",
            &"--metadatos",
        ],
        None,
    );
    assert!(r.status.success(), "{}", texto(&r));
    let id = texto(&r)
        .split("contenido: ")
        .nth(1)
        .unwrap()
        .trim()
        .to_string();
    let r = traze(&[&"detect", &m, &"--original", &o, &"--llave", &k], None);
    assert!(texto(&r).contains("comprador: 613 "), "{}", texto(&r));

    let r = traze(&[&"inspect", &m], None);
    let t = texto(&r);
    assert!(
        r.status.success() && t.contains("version: 4\nid llave: 9\n"),
        "{t}"
    );
    assert!(!t.contains("613"), "el token no va en los metadatos: {t}");
    for (llave, esperado) in [(&k, Some("613")), (&otra, None)] {
        let r = traze(
            &[
                &"inspect",
                &m,
                &"--contenido",
                &id,
                &"--llave",
                llave,
                &"--formato",
                &"json",
            ],
            None,
        );
        let j = json(&r);
        assert_eq!(
            j.campo("comprador_segun_metadatos").unwrap().texto(),
            esperado
        );
        assert_eq!(j.campo("ancho"), Some(&Valor::Numero(320.0)));
    }
    // Sin huella no se acusa a nadie.
    let s = c.ruta("s.png");
    let r = traze(
        &[
            &"embed",
            &o,
            &s,
            &"--token",
            &"613",
            &"--llave",
            &k,
            &"--visible",
            &"ana_613",
            &"--sin-invisible",
        ],
        None,
    );
    assert!(r.status.success(), "{}", texto(&r));
    let r = traze(&[&"detect", &s, &"--original", &o, &"--llave", &k], None);
    assert_eq!(r.status.code(), Some(1), "{}", texto(&r));
    // Ni la imagen original se puede pisar.
    let antes = std::fs::read(&o).unwrap();
    let r = traze(&[&"embed", &o, &o, &"--token", &"1", &"--llave", &k], None);
    assert_eq!(r.status.code(), Some(2));
    assert!(std::fs::read(&o).unwrap() == antes);
}

#[test]
fn keygen_y_acceso() {
    let c = Carpeta::nueva("keygen");
    let k = c.ruta("nueva.key");
    let r = traze(&[&"keygen", &k, &"--id", &"12"], None);
    assert!(r.status.success(), "{}", texto(&r));
    let secreto = std::fs::read_to_string(&k).unwrap();
    assert_eq!(LlaveCliente::desde_texto(&secreto).unwrap().id().0, 12);
    let hex = secreto.trim().rsplit(':').next().unwrap();
    let i = traze(&[&"inspect", &k], None);
    assert!(texto(&i).contains("id llave: 12"), "{}", texto(&i));
    for r in [&r, &i] {
        assert!(!texto(r).contains(hex));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let p = std::fs::metadata(&k).unwrap().permissions().mode();
        assert_eq!(p & 0o777, 0o600);
    }
    // No pisa una llave que ya existe.
    let r = traze(&[&"keygen", &k], None);
    assert_eq!(r.status.code(), Some(2));
    assert_eq!(std::fs::read_to_string(&k).unwrap(), secreto);

    let a = c.ruta("acceso");
    let r = traze(&[&"keygen", &a, &"--acceso"], None);
    let acceso = std::fs::read_to_string(&a).unwrap();
    let huella = traze_core::sha256::sha256(acceso.trim().as_bytes());
    let linea = format!("acceso {}\n", traze_core::sha256::hex(&huella));
    assert_eq!(texto(&r), linea);
}
