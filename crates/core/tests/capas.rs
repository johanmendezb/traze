//! Las tres capas juntas: cada una se puede apagar y ninguna estorba a la invisible.

use traze_core::{
    archivo::{self, codificar, Formato, PedidoArchivo, Referencia},
    entrada::Limites,
    metadatos,
    rng::Rng,
    visible::Posicion,
    Deteccion, Error, IdContenido, IdLlave, LlaveCliente, TokenComprador,
};
use traze_synth::Escena;

fn llave(semilla: u64) -> LlaveCliente {
    let mut r = Rng::con_semilla(semilla);
    let mut b = [0; 32];
    b.as_chunks_mut::<8>()
        .0
        .iter_mut()
        .for_each(|c| c.copy_from_slice(&r.siguiente().to_le_bytes()));
    LlaveCliente::nueva(IdLlave(3), b)
}

fn original(e: Escena, w: u32, h: u32, semilla: u64, f: Formato) -> Vec<u8> {
    let img = traze_synth::imagen(e, w, h, &mut Rng::con_semilla(semilla));
    codificar(&image::DynamicImage::ImageRgb8(img), f).unwrap()
}

fn pedido(token: u16) -> PedidoArchivo {
    PedidoArchivo::nuevo(TokenComprador(token.to_string()))
}

fn marcar(o: &[u8], p: &PedidoArchivo, k: &LlaveCliente) -> archivo::ArchivoMarcado {
    archivo::marcar(o, p, k, &Limites::default()).unwrap()
}

/// Con el original y sin él.
fn detectar(copia: &[u8], o: &[u8], k: &LlaveCliente) -> [Deteccion; 2] {
    let c = [IdContenido::de_bytes(o)];
    [Referencia::Original(o), Referencia::Contenidos(&c)]
        .map(|r| archivo::detectar(copia, r, std::slice::from_ref(k), &Limites::default()).unwrap())
}

fn tokens(d: &Deteccion) -> Vec<&str> {
    d.acusados.iter().map(|a| a.token.0.as_str()).collect()
}

#[test]
fn las_ocho_combinaciones() {
    let k = llave(1);
    for f in [Formato::Png, Formato::Jpeg] {
        let o = original(Escena::Mezcla, 512, 448, 2, f);
        let c = IdContenido::de_bytes(&o);
        for n in 0..8 {
            let (visible, invisible, meta) = (n & 1 > 0, n & 2 > 0, n & 4 > 0);
            let mut p = pedido(345);
            p.visible = visible.then(|| "Comprador 345".into());
            p.invisible = invisible;
            p.metadatos = meta;
            if n == 0 {
                let r = archivo::marcar(&o, &p, &k, &Limites::default());
                assert!(matches!(r, Err(Error::FormatoInvalido(_))));
                continue;
            }
            let m = marcar(&o, &p, &k);
            assert!(m.formato == f && m.contenido == c);
            // La invisible acusa si se escribió, y las otras dos no acusan a nadie por sí solas.
            let esperado: &[&str] = if invisible { &["345"] } else { &[] };
            for d in detectar(&m.bytes, &o, &k) {
                assert_eq!(tokens(&d), esperado, "{f:?} {n}");
            }
            let leido = metadatos::leer(&m.bytes);
            assert_eq!(leido.is_some(), meta);
            if let Some(l) = leido {
                assert_eq!((l.version, l.id_llave), (4, IdLlave(3)));
                let t = archivo::comprador_de(&l, &c, &k).unwrap();
                assert_eq!(t.0, "345");
                assert!(archivo::comprador_de(&l, &c, &llave(9)).is_none());
            }
            // La visible cambia mucho la banda de abajo; las otras no.
            let dec = |b: &[u8]| image::load_from_memory(b).unwrap().to_rgb8();
            let (a, b) = (dec(&o), dec(&m.bytes));
            let salto = (a.pixels().zip(b.pixels()))
                .filter(|(a, b)| a[0].abs_diff(b[0]) > 60)
                .count();
            assert_eq!(salto > 200, visible, "{f:?} {n}: {salto}");
        }
    }
}

/// La huella se detecta igual con el texto puesto, en cualquier banda, tras JPEG y recorte. Son pocas
/// repeticiones: comprueba que no se estorban y no reemplaza la fila del benchmark.
#[test]
fn la_visible_no_estorba_a_la_invisible() {
    let mut peor = [f64::MAX; 2];
    for (i, e) in Escena::TODAS.into_iter().enumerate() {
        for (j, pos) in [Posicion::Abajo, Posicion::Centro, Posicion::Arriba]
            .into_iter()
            .enumerate()
        {
            let s = (10 * i + j) as u64;
            let k = llave(100 + s);
            let o = original(e, 768, 640, 200 + s, Formato::Png);
            let token = (37 * s as u16 + 5) % 1024;
            let mut p = pedido(token);
            p.posicion = pos;
            p.metadatos = true;
            let puntajes = [None, Some("comprador_37@ejemplo".to_string())].map(|v| {
                p.visible = v;
                let m = marcar(&o, &p, &k);
                let img = image::load_from_memory(&m.bytes).unwrap();
                let copia = img.crop_imm(40, 24, 640, 560).to_rgb8();
                let mut jpg = Vec::new();
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 80)
                    .encode_image(&copia)
                    .unwrap();
                detectar(&jpg, &o, &k).map(|d| {
                    assert_eq!(tokens(&d), [token.to_string()], "{e:?} {pos:?}");
                    d.puntaje_maximo / d.umbral
                })
            });
            for m in 0..2 {
                peor[m] = peor[m].min(puntajes[1][m]);
            }
            println!("{e:?} {pos:?} sin y con texto: {puntajes:.2?}");
        }
    }
    println!("peor puntaje sobre umbral con texto, con original y a ciegas: {peor:.2?}");
}

#[test]
fn webp_sin_metadatos_y_cambio_de_formato() {
    let k = llave(1);
    let o = original(Escena::Mezcla, 400, 400, 2, Formato::Webp);
    let mut p = pedido(7);
    assert_eq!(marcar(&o, &p, &k).formato, Formato::Webp);
    p.metadatos = true;
    let r = archivo::marcar(&o, &p, &k, &Limites::default());
    assert!(matches!(r, Err(Error::NoSoportado(_))));
    p.formato = Some(Formato::Png);
    let m = marcar(&o, &p, &k);
    assert!(metadatos::leer(&m.bytes).is_some());
    assert_eq!(tokens(&detectar(&m.bytes, &o, &k)[0]), ["7"]);
}

/// Un PNG de pocos bytes que declara muchos píxeles se rechaza por la cabecera, antes de inflarlo.
#[test]
fn bomba_de_descompresion() {
    let l = Limites {
        pixeles: 1_000_000,
        ..Limites::default()
    };
    let img = image::DynamicImage::new_rgb8(4000, 4000);
    let b = codificar(&img, Formato::Png).unwrap();
    assert!(b.len() < 500_000, "{}", b.len());
    let r = archivo::marcar(&b, &pedido(1), &llave(1), &l);
    assert!(matches!(r, Err(Error::Limite(_))));
}

/// Deja una muestra para mirarla: `cargo test -p traze-core --test capas -- --ignored`.
#[test]
#[ignore]
fn muestra() {
    let o = original(Escena::Figuras, 900, 600, 5, Formato::Png);
    let mut p = pedido(1);
    p.visible = Some("ABCDEFGHIJKLMNOPQRSTUVWXYZ 0123456789".into());
    let m = marcar(&o, &p, &llave(1)).bytes;
    p.visible = Some("abcdefghijklmnopqrstuvwxyz .,:-_+/#@()'&".into());
    p.posicion = Posicion::Centro;
    let m = marcar(&m, &p, &llave(1)).bytes;
    std::fs::write(std::env::temp_dir().join("traze-muestra.png"), m).unwrap();
}
