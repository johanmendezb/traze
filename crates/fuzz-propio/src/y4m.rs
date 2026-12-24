//! Objetivo: el lector Y4M, en streaming y con acceso directo.

use std::io::Cursor;
use traze_core::{
    entrada::Limites,
    video::{
        y4m::{Cuadro, Escritor, Indexado, Lector},
        Clip,
    },
};

pub const TROZOS: &[&str] = &[
    "YUV4MPEG2 ",
    "FRAME",
    "FRAME\n",
    "\n",
    " W",
    " H",
    " F30:1",
    " F0:0",
    " Ip",
    " It",
    " C420",
    " C420p10",
    " C422",
    " C444",
    " A1:1",
    " XCOLORRANGE=FULL",
    " W16",
    " H16",
    ":",
];

/// Clips diminutos y bien formados de los que salen las mutaciones.
pub fn semillas() -> Vec<Vec<u8>> {
    let clip = |cabecera: &str, bytes: usize, cuadros: usize| {
        let mut v = cabecera.as_bytes().to_vec();
        for i in 0..cuadros {
            v.extend(if i % 2 == 0 {
                &b"FRAME\n"[..]
            } else {
                b"FRAME Ip\n"
            });
            v.extend((0..bytes).map(|k| (k * 7 + i) as u8));
        }
        v
    };
    vec![
        clip("YUV4MPEG2 W4 H4 F30:1 Ip A1:1 C420jpeg\n", 24, 3),
        clip("YUV4MPEG2 W1 H1\n", 3, 5),
        clip(
            "YUV4MPEG2 W5 H3 F24000:1001 C420mpeg2 XCOLORRANGE=FULL\n",
            27,
            2,
        ),
        clip("YUV4MPEG2 W16 H16 F25:1 I? C420paldv\n", 384, 1),
        clip("YUV4MPEG2 W2 H2 C420\n", 6, 0),
        clip("YUV4MPEG2 W20000 H5000 F1:1\n", 0, 1),
    ]
}

/// Límites pequeños de cuadros para que el tope también se ejercite.
fn limites() -> Limites {
    Limites {
        cuadros: 64,
        ..Limites::default()
    }
}

/// Memoria que puede retener un cuadro para una entrada de `n` bytes: `Vec` crece al doble.
fn tope_de_memoria(n: usize) -> usize {
    2 * n + 4096
}

fn leer(b: &[u8]) -> Result<(bool, usize), String> {
    let Ok(mut l) = Lector::nuevo(Cursor::new(b), limites()) else {
        return Ok((false, 0));
    };
    let cab = l.cabecera().clone();
    let l0 = Limites::default();
    if cab.ancho as u64 * cab.alto as u64 > l0.pixeles {
        return Err("aceptó una cabecera fuera de los límites".into());
    }
    let mut e = Escritor::nuevo(Vec::new(), &cab).map_err(|e| e.to_string())?;
    let mut c = Cuadro::default();
    let mut n = 0;
    loop {
        let r = l.siguiente(&mut c);
        if c.capacidad() > tope_de_memoria(b.len()) {
            return Err(format!("reservó {} bytes para {}", c.capacidad(), b.len()));
        }
        match r {
            Ok(true) => {
                e.escribir(&c).map_err(|e| e.to_string())?;
                n += 1;
            }
            Ok(false) => break,
            Err(_) => return Ok((false, n)),
        }
    }
    if e.terminar().map_err(|e| e.to_string())? != b {
        return Err("la ida y vuelta cambió los bytes".into());
    }
    Ok((true, n))
}

/// Acepta o rechaza sin pánico ni reservas de más; lo aceptado vuelve a los mismos bytes y los dos
/// lectores coinciden.
pub fn objetivo(b: &[u8]) -> Result<bool, String> {
    let (bien, n) = leer(b)?;
    let i = Indexado::nuevo(Cursor::new(b), limites());
    if i.is_ok() != bien {
        return Err(format!("un lector acepta y el otro no (streaming: {bien})"));
    }
    if let Ok(mut i) = i {
        if i.cuadros() != n {
            return Err("los lectores cuentan distintos cuadros".into());
        }
        for k in 0..n {
            i.luma(k).map_err(|e| format!("cuadro {k}: {e}"))?;
        }
    }
    Ok(bien)
}
