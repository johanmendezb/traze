//! Código corrector de errores escrito a mano para la carga de una sola copia (DEC-007).
//!
//! Código [512, 10, 240]: las 512 palabras lineales de Reed-Muller RM(1,9) más esas mismas
//! palabras sumadas a una forma cuadrática `Q`. Lleva 10 bits (1.024 identificadores). La
//! decodificación suave de máxima verosimilitud es exacta: dos transformadas rápidas de
//! Walsh-Hadamard de 512 puntos correlacionan con todas las palabras.
//!
//! Por qué no RM(1,9) completo: ese código contiene el complemento de cada palabra. Un registro
//! corrido 4 píxeles invierte el signo de los coeficientes de período 8, convierte la palabra de un
//! comprador en su complemento y acusa con puntaje alto a otro. Aquí ninguna palabra es el
//! complemento de otra: la correlación entre dos distintas es como mucho 32 de 512, y una
//! correlación negativa no acusa a nadie.
//!
//! Palabra del valor `m`: con `k = m & 511` y `s = m >> 9`, la posición `i` vale
//! `(-1)^(popcount(k & i) + s Q(i))`, `Q(i) = i0 i1 + i2 i3 + i4 i5 + i6 i7`.
//!
//! Puntaje: `u = <r, palabra> / |r|`. Si los signos del ensanchado no dependen de la imagen (llave
//! equivocada, archivo limpio, otro contenido), los signos de `r` son independientes y uniformes
//! dado `|r|`, y la desigualdad de Hoeffding da `P(u > t) <= exp(-t^2 / 2)` sin suponer nada del
//! ruido ni de cuántas posiciones se observaron. `u` nunca pasa de `sqrt(512) = 22,6`.

pub const BITS_DATOS: usize = 10;
pub const LONGITUD: usize = 512;
/// Palabras del código, contando índices que la plataforma no use.
pub const PALABRAS: usize = 1 << BITS_DATOS;
/// Cota de la probabilidad de que una detección completa acuse a alguien sin huella: cuatro veces
/// menor que la meta de 1e-3.
pub const PROB_FALSA: f64 = 2.5e-4;

#[inline]
fn cuadratica(i: usize) -> u32 {
    (((i & (i >> 1)) & 0b0101_0101) as u32).count_ones() & 1
}

pub fn codificar_valor(m: u16) -> Vec<i8> {
    let k = (m & 511) as usize;
    let s = (m >> 9) as u32 & 1;
    (0..LONGITUD)
        .map(|i| 1 - 2 * (((k & i).count_ones() + s * cuadratica(i)) & 1) as i8)
        .collect()
}

/// Umbral en sigmas cuando se prueban `hipotesis` combinaciones de versión, llave y geometría: el
/// que deja en `PROB_FALSA` la suma de las cotas de todas las palabras y todas las hipótesis.
pub fn umbral(hipotesis: usize) -> f64 {
    (2.0 * (PALABRAS as f64 * hipotesis.max(1) as f64 / PROB_FALSA).ln()).sqrt()
}

/// Cota de la probabilidad de que alguna palabra llegue a `puntaje` sin huella.
pub fn cota_falsa(puntaje: f64, hipotesis: usize) -> f64 {
    let t = puntaje.max(0.0);
    (PALABRAS as f64 * hipotesis.max(1) as f64 * (-t * t / 2.0).exp()).min(1.0)
}

/// Puntaje desde el que una palabra cuenta como posible culpable al buscar mezclas.
const SOSPECHA: f64 = 5.0;

/// Cierto si hay tres o más palabras con señal: es una mezcla que este código no resuelve.
///
/// El código es casi lineal, así que el producto de tres palabras es otra palabra, la de un comprador que
/// no participó. JPEG borra las posiciones donde tres copias promediadas no coinciden, y lo que queda se
/// parece por igual a los tres coludidos y a ese inocente. No hay forma de distinguirlos: no se acusa a
/// nadie. Con una o dos copias no pasa. Tardos (versión 3) no tiene esa estructura.
pub fn mezcla_ambigua(puntajes: &[f64]) -> bool {
    puntajes.iter().filter(|u| **u >= SOSPECHA).count() >= 3
}

/// Transformada rápida de Walsh-Hadamard en el lugar (longitud potencia de 2, sin normalizar).
pub fn fwht(v: &mut [f64]) {
    let n = v.len();
    debug_assert!(n.is_power_of_two());
    let mut h = 1;
    while h < n {
        for par in v.chunks_exact_mut(2 * h) {
            let (a, b) = par.split_at_mut(h);
            for (x, y) in a.iter_mut().zip(b) {
                (*x, *y) = (*x + *y, *x - *y);
            }
        }
        h *= 2;
    }
}

/// Puntaje en sigmas de las 1.024 palabras. `None` si la entrada no tiene la longitud del código o
/// no trae energía (por ejemplo, residuo exactamente nulo).
pub fn puntajes(correlaciones: &[f32]) -> Option<Vec<f64>> {
    if correlaciones.len() != LONGITUD {
        return None;
    }
    let energia: f64 = correlaciones.iter().map(|&x| x as f64 * x as f64).sum();
    if !energia.is_finite() || energia < 1e-9 {
        return None;
    }
    let f = 1.0 / energia.sqrt();
    let mut v: Vec<f64> = (0..PALABRAS)
        .map(|j| {
            let i = j % LONGITUD;
            let signo = 1.0 - 2.0 * (cuadratica(i) * (j / LONGITUD) as u32) as f64;
            correlaciones[i] as f64 * f * signo
        })
        .collect();
    let (a, b) = v.split_at_mut(LONGITUD);
    fwht(a);
    fwht(b);
    Some(v)
}

/// Resultado de la decodificación de máxima verosimilitud.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decodificado {
    pub valor: u16,
    pub puntaje_sigma: f64,
}

/// Palabra más probable con su puntaje. No decide si está presente: para eso está [`umbral`].
pub fn decodificar_ml(correlaciones: &[f32]) -> Option<Decodificado> {
    let p = puntajes(correlaciones)?;
    let (m, u) = p.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
    Some(Decodificado {
        valor: m as u16,
        puntaje_sigma: *u,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{mate::gauss, propiedad, prueba::*, rng::Rng};

    #[test]
    fn todas_las_palabras_ida_y_vuelta() {
        for m in 0..1024u16 {
            let c: Vec<f32> = codificar_valor(m).iter().map(|&x| x as f32).collect();
            let d = decodificar_ml(&c).unwrap();
            assert_eq!(d.valor, m);
            assert!((d.puntaje_sigma - (LONGITUD as f64).sqrt()).abs() < 1e-9);
        }
    }

    /// El código es lineal: basta con el peso de cada palabra. Ninguna baja de 240 ni pasa de 272,
    /// así que ninguna es el complemento de otra.
    #[test]
    fn distancia_minima_240_y_sin_complementos() {
        for m in 1..1024u16 {
            let peso = codificar_valor(m).iter().filter(|v| **v < 0).count();
            assert!((240..=272).contains(&peso), "palabra {m}: peso {peso}");
        }
    }

    #[test]
    fn palabra_invertida_no_acusa_a_nadie() {
        for m in 0..1024u16 {
            let c: Vec<f32> = codificar_valor(m).iter().map(|&x| -x as f32).collect();
            assert!(decodificar_ml(&c).unwrap().puntaje_sigma < 1.5);
        }
    }

    #[test]
    fn corrige_con_ruido_fuerte_y_borrados() {
        propiedad!(
            "ecc con ruido",
            10_000,
            |g| (g.entero(0, 1023) as u16, g.entero(0, 1 << 40)),
            |&(m, s): &(u16, u64)| {
                let mut r = Rng::con_semilla(s);
                // Amplitud 0,5 con ruido de sigma 1 y 10 % de posiciones borradas.
                let c: Vec<f32> = codificar_valor(m % 1024)
                    .iter()
                    .map(|&x| {
                        if r.uniforme() < 0.1 {
                            0.0
                        } else {
                            x as f32 * 0.5 + gauss(&mut r) as f32
                        }
                    })
                    .collect();
                exigir(
                    decodificar_ml(&c).unwrap().valor == m % 1024,
                    "valor equivocado",
                )
            }
        );
    }

    /// Con signos al azar la cota vale para cualquier reparto de magnitudes, también con muy pocas
    /// posiciones observadas, que es donde fallaba el puntaje anterior.
    #[test]
    fn signos_al_azar_respetan_la_cota() {
        for n in [16usize, 32, 40, 64, 200, 512] {
            let mut r = Rng::con_semilla(12 + n as u64);
            let pruebas = 4000;
            let t = 4.4; // cota: 1024 exp(-t^2/2) = 0,064 por prueba
            let sobre = (0..pruebas)
                .filter(|_| {
                    let mut c = vec![0f32; LONGITUD];
                    for _ in 0..n {
                        let i = (r.siguiente() % 512) as usize;
                        c[i] = r.signo() * (1.0 + 3.0 * r.uniforme() as f32);
                    }
                    decodificar_ml(&c).unwrap().puntaje_sigma > t
                })
                .count();
            let tasa = sobre as f64 / pruebas as f64;
            assert!(tasa <= cota_falsa(t, 1), "{n} posiciones: {tasa}");
        }
    }

    #[test]
    fn umbral_sube_con_las_hipotesis() {
        assert!((umbral(1) - 5.518).abs() < 1e-3);
        assert!(umbral(2) > umbral(1) && umbral(4096) < 7.0);
        assert!((cota_falsa(umbral(10), 10) - PROB_FALSA).abs() < 1e-9);
    }

    #[test]
    fn entrada_vacia_o_nula() {
        assert!(decodificar_ml(&[0.0; LONGITUD]).is_none());
        assert!(decodificar_ml(&[1.0; 10]).is_none());
        assert!(decodificar_ml(&[f32::NAN; LONGITUD]).is_none());
    }
}
