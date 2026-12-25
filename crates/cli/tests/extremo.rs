//! La CLI de punta a punta: marca un archivo, lo ataca y detecta, ejecutando el binario.

mod comun;

use std::path::Path;

use comun::{texto, traze, Carpeta};
use traze_attacks::{aplicar_imagen, mezclar, Ataque, Mezcla};
use traze_core::rng::Rng;

#[test]
fn embed_ataque_y_detect() {
    let c = Carpeta::nueva("extremo");
    let (k, vieja) = (c.llave("a.key", 2, 1, 0o600), c.llave("v.key", 1, 2, 0o600));
    let o = c.original("o.png", 3);
    let m = c.ruta("m.png");
    let r = traze(
        &[&"embed", &o, &m, &"--token", &"731", &"--llave", &vieja],
        None,
    );
    assert!(r.status.success(), "{}", texto(&r));

    let marcada = image::open(&m).unwrap().to_rgb8();
    let ataque = Ataque::Cadena(vec![
        Ataque::Recorte { fraccion: 0.25 },
        Ataque::Jpeg { calidad: 75 },
    ]);
    let s = c.ruta("s.png");
    aplicar_imagen(&marcada, &ataque, &mut Rng::con_semilla(4))
        .save(&s)
        .unwrap();

    // Tras rotar: la llave activa y la anterior.
    let r = traze(
        &[
            &"detect",
            &s,
            &"--original",
            &o,
            &"--llave",
            &k,
            &"--llave",
            &vieja,
        ],
        None,
    );
    let t = texto(&r);
    assert!(r.status.success() && t.contains("comprador: 731 "), "{t}");
    assert!(t.contains("llave 1, versión 4"), "{t}");

    // Por variable de entorno, sin la llave que marcó.
    let t = texto(&traze(&[&"detect", &s, &"--original", &o], Some(&k)));
    assert!(t.contains("sin marca"), "{t}");
    // Otro original.
    let otro = c.original("otro.png", 5);
    let t = texto(&traze(
        &[&"detect", &m, &"--original", &otro, &"--llave", &vieja],
        None,
    ));
    assert!(t.contains("sin marca"), "{t}");
}

/// Dos copias promediadas: salen los dos compradores y nadie más.
#[test]
fn detect_mezcla() {
    let c = Carpeta::nueva("mezcla");
    let k = c.llave("a.key", 0, 31, 0o600);
    let o = c.original("o.png", 32);
    let copias = ["15", "907"].map(|t| {
        let m = c.ruta(&format!("{t}.png"));
        let r = traze(&[&"embed", &o, &m, &"--token", &t, &"--llave", &k], None);
        assert!(r.status.success(), "{}", texto(&r));
        image::open(&m).unwrap().to_rgb8()
    });
    let s = c.ruta("s.png");
    mezclar(&copias, &Mezcla::Promedio, &mut Rng::con_semilla(33))
        .save(&s)
        .unwrap();
    let r = traze(&[&"detect", &s, &"--original", &o, &"--llave", &k], None);
    let t = texto(&r);
    assert_eq!(t.matches("comprador: ").count(), 2, "{t}");
    assert!(t.contains("mezcla de copias de 2 compradores"), "{t}");
    assert!(
        t.contains("comprador: 15 ") && t.contains("comprador: 907 "),
        "{t}"
    );
}

/// Sin el original: basta el identificador que imprimió `embed`, entre varios candidatos.
#[test]
fn detect_ciego() {
    let c = Carpeta::nueva("ciego");
    let k = c.llave("a.key", 0, 21, 0o600);
    let (o, m) = (c.original("o.png", 22), c.ruta("m.png"));
    let r = traze(&[&"embed", &o, &m, &"--token", &"58", &"--llave", &k], None);
    let t = texto(&r);
    let id = t.split("contenido: ").nth(1).unwrap().trim().to_string();
    let marcada = image::open(&m).unwrap().to_rgb8();
    let s = c.ruta("s.png");
    let ataque = Ataque::Rotacion { grados: 4.0 };
    aplicar_imagen(&marcada, &ataque, &mut Rng::con_semilla(23))
        .save(&s)
        .unwrap();
    let otro = "ab".repeat(32);
    let mut args: Vec<&dyn AsRef<Path>> = vec![&"detect", &s, &"--llave", &k];
    args.extend([&"--contenido" as &dyn AsRef<Path>, &otro]);
    let t = texto(&traze(&args, None));
    assert!(t.contains("sin marca"), "{t}");
    args.extend([&"--contenido" as &dyn AsRef<Path>, &id]);
    let t = texto(&traze(&args, None));
    assert!(t.contains("comprador: 58 ") && t.contains(&id), "{t}");
}

#[test]
fn errores_claros() {
    let c = Carpeta::nueva("errores");
    let o = c.original("o.png", 3);
    let k = c.llave("a.key", 0, 1, 0o600);
    let m = c.ruta("m.png");
    let falla = |args: &[&dyn AsRef<Path>], que: &str| {
        let r = traze(args, None);
        let t = texto(&r);
        assert!(!r.status.success() && t.contains(que), "{t}");
    };
    falla(
        &[&"embed", &o, &m, &"--token", &"1024", &"--llave", &k],
        "entre 0 y 1023",
    );
    falla(&[&"embed", &o, &m, &"--token", &"1"], "TRAZE_LLAVE_ARCHIVO");
    falla(&[&"detect", &o, &"--llave", &k], "--contenido");
    falla(
        &[&"detect", &o, &"--llave", &k, &"--contenido", &"abc"],
        "64 caracteres",
    );
    #[cfg(unix)]
    {
        let abierta = c.llave("b.key", 0, 1, 0o644);
        falla(
            &[&"embed", &o, &m, &"--token", &"1", &"--llave", &abierta],
            "chmod 600",
        );
    }
    assert!(!m.exists());
}

/// Un clip Y4M y una carpeta PNG: marcar, detectar en los dos modos y no acusar al limpio.
#[test]
fn video_y4m_y_carpeta_png() {
    use traze_core::video::y4m::Escritor;
    let c = Carpeta::nueva("video");
    let k = c.llave("a.key", 1, 21, 0o600);
    let v = traze_synth::Video::nuevo(320, 192, 40, 1, &mut Rng::con_semilla(8));
    let y4m = c.ruta("o.y4m");
    let mut e = Escritor::nuevo(std::fs::File::create(&y4m).unwrap(), v.cabecera()).unwrap();
    (0..40).for_each(|i| e.escribir(&v.cuadro(i)).unwrap());
    let carpeta = c.ruta("cuadros");
    std::fs::create_dir_all(&carpeta).unwrap();
    for i in 0..12 {
        let mut y = Vec::new();
        v.y(i, &mut y);
        image::GrayImage::from_raw(320, 192, y)
            .unwrap()
            .save(carpeta.join(format!("c{i}.png")))
            .unwrap();
    }
    for (o, m) in [(&y4m, "m.y4m"), (&carpeta, "marcados")] {
        let mut salidas = Vec::new();
        for (hilos, m) in [("1", format!("1{m}")), ("5", m.to_string())] {
            let m = c.ruta(&m);
            let r = traze(
                &[
                    &"embed", o, &m, &"--token", &"512", &"--llave", &k, &"--hilos", &hilos,
                ],
                None,
            );
            assert!(r.status.success(), "{}", texto(&r));
            salidas.push((m, texto(&r)));
        }
        let (m, t) = &salidas[1];
        if m.is_file() {
            assert!(std::fs::read(m).unwrap() == std::fs::read(&salidas[0].0).unwrap());
        }
        let id = t.split("contenido: ").nth(1).unwrap().trim().to_string();
        for (s, extra, valor, hallado) in [
            (m, "--original", o.as_path(), true),
            (m, "--contenido", Path::new(&id), true),
            (o, "--original", o.as_path(), false),
            (o, "--contenido", Path::new(&id), false),
        ] {
            let r = texto(&traze(
                &[&"detect", s, &extra, &valor, &"--llave", &k],
                None,
            ));
            assert_eq!(r.contains("comprador: 512 "), hallado, "{r}");
            assert_eq!(r.contains("sin marca"), !hallado, "{r}");
        }
    }
    // La salida no puede pisar la entrada.
    let antes = std::fs::read(&y4m).unwrap();
    let r = traze(
        &[&"embed", &y4m, &y4m, &"--token", &"1", &"--llave", &k],
        None,
    );
    assert!(!r.status.success());
    assert!(std::fs::read(&y4m).unwrap() == antes);
}
