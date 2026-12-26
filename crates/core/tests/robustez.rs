//! El detector ante imágenes extremas: no debe entrar en pánico ni acusar a quien no está en la copia.
//! Cada caso sale de su número, así que una falla se repite con solo ese número.

use std::sync::atomic::{AtomicUsize, Ordering};

use image::{DynamicImage, Rgb, RgbImage};
use traze_core::{
    afin::bicubica,
    capas, color,
    imagen::{detectar, detectar_ciego_forzado, geometria_completa},
    proyectiva::Proyectiva,
    rng::Rng,
    Acusado, IdContenido, LlaveCliente, Modo, PlanoY,
};
use traze_synth::Escena;

const C: IdContenido = IdContenido([1; 32]);
const COMPRADOR: u16 = 402;

fn llave() -> LlaveCliente {
    LlaveCliente::desde_bytes([6; 32])
}

fn entre(r: &mut Rng, lo: u32, hi: u32) -> u32 {
    lo + (r.siguiente() % u64::from(hi - lo + 1)) as u32
}

fn lados(r: &mut Rng) -> (u32, u32) {
    let n = entre(r, 1, 256);
    match entre(r, 0, 19) {
        0 => (1, 1),
        1 => (1, n),
        2 => (n, 1),
        3 => (8, 8),
        4 => (9, 7),
        5 => (0, 0),
        6 => (0, n),
        7 => (n, 0),
        8 => (31, 33),
        9 => (32, 32),
        10 => (entre(r, 1, 16), entre(r, 1, 16)),
        11 => (256, 256),
        12 => (entre(r, 30, 40), entre(r, 200, 256)),
        13 => (entre(r, 200, 256), entre(r, 30, 40)),
        14 => (entre(r, 48, 128) | 1, entre(r, 48, 128) | 1),
        _ => (entre(r, 32, 256), entre(r, 32, 256)),
    }
}

/// Una imagen sin marca: color liso, ruido, tablero, rayas o una escena.
fn limpia(r: &mut Rng, w: u32, h: u32) -> RgbImage {
    let gris = |v: u8| Rgb([v; 3]);
    match entre(r, 0, 5) {
        0 => {
            let v = [0, 255, 128][entre(r, 0, 2) as usize];
            RgbImage::from_pixel(w, h, gris(v))
        }
        1 => RgbImage::from_fn(w, h, |_, _| {
            let v = r.siguiente().to_le_bytes();
            Rgb([v[0], v[1], v[2]])
        }),
        2 => {
            let p = entre(r, 1, 4);
            RgbImage::from_fn(w, h, |x, y| gris(255 * ((x / p + y / p) % 2) as u8))
        }
        3 => {
            let (a, b) = (entre(r, 0, 9), entre(r, 0, 9));
            RgbImage::from_fn(w, h, |x, y| gris((x * a + y * b) as u8))
        }
        _ if w >= 32 && h >= 32 => {
            let e = Escena::TODAS[entre(r, 0, 5) as usize];
            traze_synth::imagen(e, w, h, r)
        }
        _ => RgbImage::from_fn(w, h, |x, y| gris((x * 37 + y * 91) as u8)),
    }
}

/// Toma la imagen desde otro punto de vista, a veces con el horizonte dentro.
fn deformar(r: &mut Rng, f: &RgbImage, w: u32, h: u32) -> RgbImage {
    let y = color::luminancia(f);
    let mut m = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let fuerza = if entre(r, 0, 2) == 0 { 0.02 } else { 0.004 };
    let tope = [0.4, 0.4, 40.0, 0.4, 0.4, 40.0, fuerza, fuerza];
    for (x, t) in m[..8].iter_mut().zip(tope) {
        *x += (2.0 * r.uniforme() - 1.0) * t;
    }
    muestrear(&y, &Proyectiva { m }, w, h)
}

fn muestrear(y: &PlanoY, g: &Proyectiva, w: u32, h: u32) -> RgbImage {
    RgbImage::from_fn(w, h, |x, v| {
        let (ox, oy) = g.aplicar(f64::from(x), f64::from(v));
        let p = bicubica(y, ox, oy).unwrap_or(128.0);
        Rgb([p.round().clamp(0.0, 255.0) as u8; 3])
    })
}

fn mezclar(r: &mut Rng, a: &RgbImage, b: &RgbImage) -> RgbImage {
    let (modo, corte) = (entre(r, 0, 2), entre(r, 0, a.width().max(1)));
    RgbImage::from_fn(a.width(), a.height(), |x, y| {
        let (p, q) = (a.get_pixel(x, y), b.get_pixel(x, y));
        match modo {
            0 => Rgb([0, 1, 2].map(|k| ((u16::from(p[k]) + u16::from(q[k])) / 2) as u8)),
            1 if x < corte => *p,
            1 => *q,
            _ if (x / 16 + y / 16) % 2 == 0 => *p,
            _ => *q,
        }
    })
}

struct Caso {
    copia: RgbImage,
    original: RgbImage,
    marcada: bool,
}

fn caso(n: u64) -> Caso {
    let mut r = Rng::con_semilla(0x7261_7374_0000 + n);
    let (w, h) = lados(&mut r);
    let marcada = entre(&mut r, 0, 3) == 0;
    let (mut copia, mut original) = if marcada {
        let (bw, bh) = (entre(&mut r, 128, 256), entre(&mut r, 128, 256));
        let o = limpia(&mut r, bw, bh);
        let m = capas::marcar_rgb(&o, COMPRADOR, &llave(), &C);
        let c = match entre(&mut r, 0, 3) {
            // Recorte, a veces mínimo.
            0 => {
                let (cw, ch) = (w.min(bw), h.min(bh));
                let (x, y) = (entre(&mut r, 0, bw - cw), entre(&mut r, 0, bh - ch));
                image::imageops::crop_imm(&m, x, y, cw, ch).to_image()
            }
            1 => deformar(&mut r, &m, w, h),
            2 => mezclar(&mut r, &m, &o),
            _ => m,
        };
        (c, o)
    } else {
        let c = limpia(&mut r, w, h);
        let c = match entre(&mut r, 0, 3) {
            0 => {
                let otra = limpia(&mut r, w, h);
                mezclar(&mut r, &c, &otra)
            }
            1 => {
                let base = limpia(&mut r, 128, 128);
                deformar(&mut r, &base, w, h)
            }
            _ => c,
        };
        let o = c.clone();
        (c, o)
    };
    // Con el original, también uno de otro tamaño o que no tiene nada que ver.
    if entre(&mut r, 0, 2) == 0 {
        let (ow, oh) = lados(&mut r);
        original = limpia(&mut r, ow, oh);
    }
    // Un poco de ruido para que la copia limpia no sea idéntica al original.
    if !marcada && entre(&mut r, 0, 1) == 0 {
        for v in copia.iter_mut() {
            *v = v.saturating_add((r.siguiente() % 4) as u8);
        }
    }
    Caso {
        copia,
        original,
        marcada,
    }
}

fn probar(n: u64) {
    let c = caso(n);
    let llaves = [llave()];
    let revisar = |que: &str, acusados: &[Acusado]| {
        let bien = |a: &Acusado| c.marcada && a.token.0 == COMPRADOR.to_string();
        assert!(
            acusados.iter().all(bien),
            "caso {n}, {que}: acusó a {:?}",
            acusados.iter().map(|a| &a.token.0).collect::<Vec<_>>()
        );
    };
    let copia = DynamicImage::ImageRgb8(c.copia.clone());
    let original = DynamicImage::ImageRgb8(c.original.clone());
    let d = detectar(&copia, None, Modo::Ciego, &[C], &llaves).unwrap();
    revisar("a ciegas", &d.acusados);
    // Ajustar la geometría a la copia entera tampoco debe caerse.
    geometria_completa(&c.copia, &d, &llaves[0]);
    let d = detectar(&copia, Some(&original), Modo::Informado, &[C], &llaves).unwrap();
    revisar("con el original", &d.acusados);
    // Geometrías dadas y disparatadas, con horizontes dentro de la copia.
    let mut r = Rng::con_semilla(n);
    let mut m = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    for (x, t) in m[..8]
        .iter_mut()
        .zip([2.0, 2.0, 500.0, 2.0, 2.0, 500.0, 0.05, 0.05])
    {
        *x += (2.0 * r.uniforme() - 1.0) * t;
    }
    let d = detectar_ciego_forzado(&c.copia, &[C], &llaves[0], &[Proyectiva { m }]);
    revisar("geometría forzada", &d.acusados);
}

/// Corre los casos en cuatro hilos y reúne todos los que fallan.
fn correr(desde: u64, cuantos: usize) {
    let siguiente = AtomicUsize::new(0);
    let fallas = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let i = siguiente.fetch_add(1, Ordering::Relaxed);
                if i >= cuantos {
                    break;
                }
                let n = desde + i as u64;
                if std::panic::catch_unwind(|| probar(n)).is_err() {
                    fallas.lock().unwrap().push(n);
                }
            });
        }
    });
    let mut f = fallas.into_inner().unwrap();
    f.sort_unstable();
    assert!(f.is_empty(), "casos que fallan: {f:?}");
}

#[test]
fn imagenes_extremas() {
    correr(0, 120);
}

/// `TRAZE_ROBUSTEZ_N=3000 cargo test -p traze-core --test robustez -- --ignored`
#[test]
#[ignore = "larga"]
fn imagenes_extremas_larga() {
    let n = std::env::var("TRAZE_ROBUSTEZ_N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3000);
    correr(1000, n);
}
