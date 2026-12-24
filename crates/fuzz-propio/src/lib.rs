//! Arnés de fuzzing propio (DEC-017): muta semillas con `rng`, corre un objetivo y guarda la primera entrada
//! que lo rompe. Un fallo es un pánico o un error que el propio objetivo informa.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Mutex,
};

use traze_core::rng::Rng;

pub mod y4m;

/// Bytes que suelen romper lectores de texto y de binario.
const INTERESANTES: [u8; 16] = [
    0, 1, 9, 10, 13, 32, 43, 45, 48, 57, 58, 70, 127, 128, 254, 255,
];
const NUMEROS: [&str; 12] = [
    "0",
    "1",
    "-1",
    "20000",
    "20001",
    "65535",
    "65536",
    "4294967295",
    "4294967296",
    "9999999999",
    "18446744073709551616",
    "1e9",
];
const LARGO_MAXIMO: usize = 1 << 14;

fn hasta(r: &mut Rng, n: usize) -> usize {
    (r.siguiente() % n.max(1) as u64) as usize
}

/// Aplica de 1 a 8 mutaciones a una semilla. `trozos` son fragmentos del formato que conviene insertar.
pub fn mutar(semilla: &[u8], otra: &[u8], trozos: &[&str], r: &mut Rng) -> Vec<u8> {
    let mut v = semilla.to_vec();
    for _ in 0..1 + hasta(r, 8) {
        let n = v.len();
        let p = hasta(r, n);
        match hasta(r, 9) {
            0 if n > 0 => v[p] ^= 1 << hasta(r, 8),
            1 if n > 0 => v[p] = INTERESANTES[hasta(r, INTERESANTES.len())],
            2 => v.truncate(hasta(r, n + 1)),
            3 if n > 0 => {
                let fin = (p + 1 + hasta(r, 64)).min(n);
                v.drain(p..fin);
            }
            4 if n > 0 => {
                // Repite un tramo.
                let fin = (p + 1 + hasta(r, 256)).min(n);
                let t = v[p..fin].to_vec();
                v.splice(fin..fin, t);
            }
            5 => {
                let t = trozos[hasta(r, trozos.len())].bytes();
                v.splice(p..p, t);
            }
            6 => {
                // Cambia un número entero por uno extremo.
                let i = v[p..].iter().position(u8::is_ascii_digit).map(|i| i + p);
                if let Some(i) = i {
                    let largo = v[i..].iter().take_while(|b| b.is_ascii_digit()).count();
                    v.splice(i..i + largo, NUMEROS[hasta(r, NUMEROS.len())].bytes());
                }
            }
            7 => {
                // Cruza con otra semilla.
                let q = hasta(r, otra.len());
                v.truncate(p);
                v.extend_from_slice(&otra[q..]);
            }
            _ if n > 0 => v[p] = r.siguiente() as u8,
            _ => v.push(r.siguiente() as u8),
        }
    }
    v.truncate(LARGO_MAXIMO);
    v
}

#[derive(Debug)]
pub struct Fallo {
    /// Número de entrada: con la misma semilla base se repite.
    pub entrada: u64,
    pub motivo: String,
    pub bytes: Vec<u8>,
}

/// Prueba `cuantas` entradas. El objetivo dice si la entrada fue aceptada. Devuelve el número de aceptadas.
pub fn correr(
    base: u64,
    cuantas: u64,
    hilos: usize,
    semillas: &[Vec<u8>],
    trozos: &[&str],
    objetivo: impl Fn(&[u8]) -> Result<bool, String> + Sync,
) -> Result<u64, Fallo> {
    let (siguiente, aceptadas) = (AtomicU64::new(0), AtomicU64::new(0));
    let alto = AtomicBool::new(false);
    let fallo = Mutex::new(None);
    std::thread::scope(|s| {
        for _ in 0..hilos.max(1) {
            s.spawn(|| {
                while !alto.load(Ordering::Relaxed) {
                    let i = siguiente.fetch_add(1, Ordering::Relaxed);
                    if i >= cuantas {
                        break;
                    }
                    let mut r = Rng::con_semilla(base.wrapping_add(i));
                    let a = &semillas[hasta(&mut r, semillas.len())];
                    let b = &semillas[hasta(&mut r, semillas.len())];
                    let e = mutar(a, b, trozos, &mut r);
                    let motivo = match catch_unwind(AssertUnwindSafe(|| objetivo(&e))) {
                        Ok(Ok(si)) => {
                            aceptadas.fetch_add(si as u64, Ordering::Relaxed);
                            continue;
                        }
                        Ok(Err(m)) => m,
                        Err(_) => "pánico".into(),
                    };
                    alto.store(true, Ordering::Relaxed);
                    fallo
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .get_or_insert(Fallo {
                            entrada: i,
                            motivo,
                            bytes: e,
                        });
                }
            });
        }
    });
    match fallo.into_inner().unwrap_or_else(|e| e.into_inner()) {
        Some(f) => Err(f),
        None => Ok(aceptadas.into_inner()),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un lector con un pánico plantado: ancho 65.536 en una cabecera bien formada.
    #[test]
    fn encuentra_un_panico_plantado() {
        let t = std::time::Instant::now();
        let r = correr(1, 5_000_000, 4, &y4m::semillas(), y4m::TROZOS, |b| {
            let texto = String::from_utf8_lossy(b);
            if texto.starts_with("YUV4MPEG2") && texto.contains(" W65536 ") {
                std::panic::resume_unwind(Box::new("plantado"));
            }
            Ok(true)
        });
        let f = r.expect_err("no lo encontró");
        assert_eq!(f.motivo, "pánico");
        assert!(t.elapsed().as_secs() < 60);
    }

    #[test]
    fn lector_y4m_sin_fallos() {
        let r = correr(2, 20_000, 4, &y4m::semillas(), y4m::TROZOS, y4m::objetivo);
        let n = r.unwrap_or_else(|f| panic!("{f:?}"));
        // Si casi todo se rechazara en la firma, no se probaría nada más.
        assert!(n > 500 && n < 19_500, "{n} aceptadas");
    }
}
