//! Cuerpos multipart dañados contra el servicio: ninguno puede causar un pánico ni un 500.
//! Va en un archivo aparte porque cuenta los pánicos de todo el proceso.

mod comun;

use std::{
    sync::atomic::{AtomicUsize, Ordering::SeqCst},
    time::Duration,
};

use comun::*;
use traze_core::{rng::Rng, IdContenido};
use traze_service::{arrancar_en_hilo, clientes::Clientes, config::Config, registro::Registro};

const MUTACIONES: usize = 5000;
static PANICOS: AtomicUsize = AtomicUsize::new(0);

fn al_azar(r: &mut Rng, n: usize) -> usize {
    (r.siguiente() % n.max(1) as u64) as usize
}

/// Trozos que suelen confundir a un lector de multipart.
const TROZOS: [&[u8]; 8] = [
    b"\r\n",
    b"--separador-de-prueba-7f3a",
    b"--separador-de-prueba-7f3a--\r\n",
    b"Content-Disposition: form-data; name=\"archivo\"\r\n\r\n",
    b"name=\"token\"",
    b"\r\n\r\n",
    b"\0\0\0\0",
    b"\xff\xff\xff\xff",
];

fn mutar(r: &mut Rng, b: &mut Vec<u8>) {
    for _ in 0..1 + al_azar(r, 4) {
        let i = al_azar(r, b.len() + 1);
        // La mitad de los cambios cae en las cabeceras del principio, donde está la estructura.
        let i = if al_azar(r, 2) == 0 {
            i.min(al_azar(r, 200))
        } else {
            i
        }
        .min(b.len());
        let n = 1 + al_azar(r, 64);
        match al_azar(r, 6) {
            0 if i < b.len() => b[i] ^= 1 << al_azar(r, 8),
            1 => b.truncate(i),
            2 => {
                let fin = (i + n).min(b.len());
                b.drain(i..fin);
            }
            3 => {
                let t = TROZOS[al_azar(r, TROZOS.len())];
                b.splice(i..i, t.iter().copied());
            }
            4 => {
                let copia = b[i..(i + n * 8).min(b.len())].to_vec();
                b.splice(i..i, copia);
            }
            _ => {
                for v in b.iter_mut().skip(i).take(n) {
                    *v = r.siguiente() as u8;
                }
            }
        }
    }
}

#[test]
fn cuerpos_mutados_sin_panico_ni_500() {
    let anterior = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        PANICOS.fetch_add(1, SeqCst);
        anterior(p);
    }));
    let k = [llave(1, 1)];
    let texto = archivo_de_clientes(&[("a", &k)]);
    let mut cfg = Config::con_clientes(Clientes::de_texto(&texto).unwrap());
    // Sin cupo de sobra, casi todo terminaría en 429 antes de leer el cuerpo.
    cfg.cupo = MUTACIONES + 10;
    cfg.ventana = Duration::from_secs(3600);
    let d = arrancar_en_hilo(cfg, Registro::capturado().0);

    let img = imagen(1, 48, 48);
    let id = IdContenido::de_bytes(&img).a_hex();
    let bases = [
        (
            "/v1/embed",
            partes(&[("archivo", &img), ("token", b"5"), ("formato", b"png")]),
        ),
        (
            "/v1/detect",
            partes(&[("sospechosa", &img), ("contenido", id.as_bytes())]),
        ),
        (
            "/v1/detect",
            partes(&[("sospechosa", &img), ("original", &img)]),
        ),
    ];
    let autorizacion = format!("Bearer {}", acceso("a"));
    let mut r = Rng::con_semilla(77);
    let mut codigos = std::collections::BTreeMap::new();
    for n in 0..MUTACIONES {
        let (ruta, (tipo, cuerpo)) = &bases[n % bases.len()];
        let (mut tipo, mut cuerpo) = (tipo.clone(), cuerpo.clone());
        if al_azar(&mut r, 10) == 0 {
            // También el separador anunciado, con texto que siga siendo una cabecera válida.
            let i = al_azar(&mut r, tipo.len());
            let c = b" ;=\"-/abz09"[al_azar(&mut r, 11)] as char;
            tipo.replace_range(i..i + 1, &c.to_string());
        } else {
            mutar(&mut r, &mut cuerpo);
        }
        let res = enviar_cuerpo(d, ruta, &autorizacion, &tipo, &cuerpo);
        assert!(
            res.codigo < 500,
            "mutación {n}: {} {}",
            res.codigo,
            res.texto()
        );
        *codigos.entry(res.codigo).or_insert(0) += 1;
    }
    assert_eq!(PANICOS.load(SeqCst), 0);
    // Las mutaciones llegan hasta el cálculo y también se rechazan.
    assert!(
        codigos.contains_key(&200) && codigos.contains_key(&400),
        "{codigos:?}"
    );
    assert_eq!(obtener(d, "/salud", None).codigo, 200);
    eprintln!("{codigos:?}");
}
