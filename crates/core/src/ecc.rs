//! Código corrector de errores escrito a mano para la carga de una sola copia (DEC-007).
//!
//! Código elegido para H1: Reed-Muller de primer orden RM(1,9), es decir, el código biortogonal
//! [512, 10, 256]. Lleva 10 bits (1.024 identificadores), y su distancia mínima de 256 es la máxima
//! posible para esa tasa (cota de Plotkin). Con solo 1.024 palabras, la decodificación suave de
//! máxima verosimilitud es exacta y barata: una transformada rápida de Walsh-Hadamard de 512
//! puntos da la correlación con todas las palabras a la vez. Esa misma correlación, normalizada por
//! el ruido estimado, es el puntaje en sigmas que controla las falsas acusaciones.
//!
//! Palabra del valor `m` (10 bits): con `k = m & 511` y `s = m >> 9`, la posición `i` vale
//! `(-1)^(popcount(k & i) + s)`.

pub const BITS_DATOS: usize = 10;
pub const LONGITUD: usize = 512;

/// Codifica los 10 bits bajos de `datos` (dos bytes, little endian) como 512 signos ±1.
pub fn codificar(datos: &[u8]) -> Vec<i8> {
    let lo = *datos.first().unwrap_or(&0) as u16;
    let hi = *datos.get(1).unwrap_or(&0) as u16;
    codificar_valor((lo | (hi << 8)) & 0x3FF)
}

pub fn codificar_valor(m: u16) -> Vec<i8> {
    let k = (m & 511) as u32;
    let s = (m >> 9) as u32 & 1;
    (0..LONGITUD as u32)
        .map(|i| {
            if ((k & i).count_ones() + s) % 2 == 0 {
                1
            } else {
                -1
            }
        })
        .collect()
}

/// Resultado de la decodificación de máxima verosimilitud.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decodificado {
    pub valor: u16,
    /// Correlación con la palabra elegida en desviaciones típicas del ruido estimado.
    pub puntaje_sigma: f64,
}

/// Transformada rápida de Walsh-Hadamard en el lugar (longitud potencia de 2, sin normalizar).
pub fn fwht(v: &mut [f64]) {
    let n = v.len();
    debug_assert!(n.is_power_of_two());
    let mut h = 1;
    while h < n {
        for i in (0..n).step_by(2 * h) {
            for j in i..i + h {
                let (a, b) = (v[j], v[j + h]);
                v[j] = a + b;
                v[j + h] = a - b;
            }
        }
        h *= 2;
    }
}

/// Decodificación suave de máxima verosimilitud con su puntaje. `None` si la entrada no tiene la
/// longitud del código o no trae energía (por ejemplo, residuo exactamente nulo).
pub fn decodificar_ml(correlaciones: &[f32]) -> Option<Decodificado> {
    if correlaciones.len() != LONGITUD {
        return None;
    }
    let mut v: Vec<f64> = correlaciones.iter().map(|&c| c as f64).collect();
    let energia: f64 = v.iter().map(|x| x * x).sum();
    // Posiciones borradas (sin ninguna observación) valen exactamente cero y no cuentan en la
    // estimación del ruido; si contaran, el puntaje de un archivo limpio saldría inflado.
    let n_efectivo = v.iter().filter(|x| **x != 0.0).count();
    if !energia.is_finite() || energia < 1e-9 || n_efectivo < 32 {
        return None;
    }
    fwht(&mut v);
    let (k, h) = v
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .map(|(k, h)| (k, *h))?;
    let n = n_efectivo as f64;
    // Ruido: energía que queda tras quitar la proyección sobre la palabra elegida.
    let resto = (energia - h * h / n).max(energia * 1e-12);
    let sigma = (resto / (n - 1.0)).sqrt();
    let puntaje = h.abs() / (sigma * n.sqrt());
    let s = if h < 0.0 { 1u16 } else { 0 };
    Some(Decodificado {
        valor: (k as u16) | (s << 9),
        puntaje_sigma: puntaje,
    })
}

/// Decodificación suave: devuelve los 10 bits en dos bytes (little endian), sin decidir si la
/// palabra está presente. Para eso está el puntaje de `decodificar_ml`.
pub fn decodificar_suave(correlaciones: &[f32]) -> Option<Vec<u8>> {
    decodificar_ml(correlaciones).map(|d| d.valor.to_le_bytes().to_vec())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::rng::Rng;

    fn gauss(r: &mut Rng) -> f32 {
        let u1 = r.uniforme().max(1e-300);
        let u2 = r.uniforme();
        ((-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()) as f32
    }

    #[test]
    fn todas_las_palabras_ida_y_vuelta() {
        for m in 0..1024u16 {
            let c: Vec<f32> = codificar_valor(m).iter().map(|&x| x as f32).collect();
            let d = decodificar_ml(&c).unwrap();
            assert_eq!(d.valor, m);
            assert_eq!(decodificar_suave(&c).unwrap(), m.to_le_bytes().to_vec());
        }
    }

    #[test]
    fn distancia_minima_256() {
        let a = codificar_valor(5);
        for m in [0u16, 1, 6, 517, 1023] {
            let b = codificar_valor(m);
            let d = a.iter().zip(&b).filter(|(x, y)| x != y).count();
            assert!(d >= 256, "distancia {d}");
        }
    }

    #[test]
    fn corrige_con_ruido_fuerte() {
        let mut r = Rng::con_semilla(11);
        // Amplitud 0,5 con ruido de sigma 1 por posición: muy por debajo de un bit duro fiable.
        for t in 0..200 {
            let m = (r.siguiente() % 1024) as u16;
            let c: Vec<f32> = codificar_valor(m)
                .iter()
                .map(|&x| x as f32 * 0.5 + gauss(&mut r))
                .collect();
            let d = decodificar_ml(&c).unwrap();
            assert_eq!(d.valor, m, "prueba {t}");
            assert!(d.puntaje_sigma > 6.0);
        }
    }

    #[test]
    fn ruido_puro_da_puntaje_bajo() {
        let mut r = Rng::con_semilla(12);
        let mut sobre = 0;
        for _ in 0..2000 {
            let c: Vec<f32> = (0..LONGITUD).map(|_| gauss(&mut r)).collect();
            if decodificar_ml(&c).unwrap().puntaje_sigma > 5.0 {
                sobre += 1;
            }
        }
        assert!(sobre <= 3, "{sobre} sobre 5 sigma");
    }

    #[test]
    fn borrados_no_inflan_el_puntaje() {
        let mut r = Rng::con_semilla(13);
        let mut sobre = 0;
        for _ in 0..2000 {
            let c: Vec<f32> = (0..LONGITUD)
                .map(|i| if i % 2 == 0 { gauss(&mut r) } else { 0.0 })
                .collect();
            if decodificar_ml(&c).unwrap().puntaje_sigma > 5.0 {
                sobre += 1;
            }
        }
        assert!(sobre <= 3, "{sobre} sobre 5 sigma");
    }

    #[test]
    fn entrada_vacia_o_nula() {
        assert!(decodificar_ml(&[0.0; LONGITUD]).is_none());
        assert!(decodificar_ml(&[1.0; 10]).is_none());
    }
}
