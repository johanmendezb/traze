//! Arnés de propiedades propio (DEC-017): casos al azar sobre `rng`, semilla del fallo en el
//! mensaje y reducción simple. Solo existe en pruebas y con la feature `arnes`.
//!
//! - `TRAZE_CASOS` sube o baja el número de casos.
//! - `TRAZE_SEMILLA_CASO` corre un único caso con la semilla que imprimió un fallo.

use crate::rng::Rng;

pub type Veredicto = Result<(), String>;

pub fn exigir(condicion: bool, que: &str) -> Veredicto {
    if condicion {
        Ok(())
    } else {
        Err(que.to_string())
    }
}

/// Generador de valores al azar.
pub struct Gen {
    pub rng: Rng,
}

impl Gen {
    pub fn con_semilla(s: u64) -> Self {
        Self {
            rng: Rng::con_semilla(s),
        }
    }
    /// Entero en `[lo, hi]`.
    pub fn entero(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.rng.siguiente() % (hi - lo + 1)
    }
    pub fn real(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.rng.uniforme()
    }
    pub fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.rng.siguiente() as u8).collect()
    }
    pub fn reales(&mut self, n: usize, lo: f64, hi: f64) -> Vec<f32> {
        (0..n).map(|_| self.real(lo, hi) as f32).collect()
    }
}

/// Versiones más simples de un caso, de la más agresiva a la menos.
pub trait Reducir: Sized {
    fn reducciones(&self) -> Vec<Self> {
        Vec::new()
    }
}

macro_rules! reducir_enteros {
    ($($t:ty),*) => {$(impl Reducir for $t {
        fn reducciones(&self) -> Vec<Self> {
            let mut v = Vec::new();
            if *self != 0 { v.push(0); v.push(*self / 2); v.push(*self - 1); }
            v.dedup();
            v.retain(|x| x != self);
            v
        }
    })*};
}
reducir_enteros!(u8, u16, u32, u64, usize);

macro_rules! reducir_reales {
    ($($t:ty),*) => {$(impl Reducir for $t {
        fn reducciones(&self) -> Vec<Self> {
            let mut v = vec![0.0, self.trunc(), *self / 2.0];
            v.retain(|x| x.abs() < self.abs());
            v
        }
    })*};
}
reducir_reales!(f32, f64);

impl<T: Clone + Reducir> Reducir for Vec<T> {
    fn reducciones(&self) -> Vec<Self> {
        let n = self.len();
        let mut v = Vec::new();
        // Quitar trozos cada vez más pequeños y luego simplificar elementos uno a uno.
        let mut t = n / 2;
        while t > 0 {
            for i in (0..n).step_by(t) {
                let mut c = self.clone();
                c.drain(i..(i + t).min(n));
                v.push(c);
            }
            t /= 2;
        }
        for i in 0..n.min(64) {
            for r in self[i].reducciones() {
                let mut c = self.clone();
                c[i] = r;
                v.push(c);
            }
        }
        v
    }
}

impl<A: Clone + Reducir, B: Clone + Reducir> Reducir for (A, B) {
    fn reducciones(&self) -> Vec<Self> {
        let mut v: Vec<Self> = self
            .0
            .reducciones()
            .into_iter()
            .map(|a| (a, self.1.clone()))
            .collect();
        v.extend(
            self.1
                .reducciones()
                .into_iter()
                .map(|b| (self.0.clone(), b)),
        );
        v
    }
}

fn de_entorno(nombre: &str) -> Option<u64> {
    std::env::var(nombre).ok()?.trim().parse().ok()
}

/// Corre la propiedad y devuelve el mensaje del primer fallo, ya reducido.
pub fn comprobar<T: std::fmt::Debug + Reducir>(
    nombre: &str,
    casos: u64,
    generar: impl Fn(&mut Gen) -> T,
    probar: impl Fn(&T) -> Veredicto,
) -> Veredicto {
    let base = nombre.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    });
    let unica = de_entorno("TRAZE_SEMILLA_CASO");
    let casos = if unica.is_some() {
        1
    } else {
        de_entorno("TRAZE_CASOS").unwrap_or(casos)
    };
    for i in 0..casos {
        let semilla = unica.unwrap_or_else(|| base.wrapping_add(i));
        let mut caso = generar(&mut Gen::con_semilla(semilla));
        let Err(mut motivo) = probar(&caso) else {
            continue;
        };
        let mut pasos = 0;
        'reducir: while pasos < 10_000 {
            for c in caso.reducciones() {
                pasos += 1;
                if let Err(m) = probar(&c) {
                    caso = c;
                    motivo = m;
                    continue 'reducir;
                }
            }
            break;
        }
        return Err(format!(
            "propiedad '{nombre}' falla en el caso {i}: {motivo}\n  repetir con TRAZE_SEMILLA_CASO={semilla}\n  caso reducido: {caso:?}"
        ));
    }
    Ok(())
}

/// `propiedad!(nombre, casos, generador, comprobación)`: falla la prueba con la semilla del caso.
#[macro_export]
macro_rules! propiedad {
    ($nombre:expr, $casos:expr, $gen:expr, $probar:expr) => {
        if let Err(m) = $crate::prueba::comprobar($nombre, $casos, $gen, $probar) {
            panic!("{m}");
        }
    };
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_fallo_imprime_la_semilla_y_se_reproduce() {
        let gen = |g: &mut Gen| g.entero(0, 1000);
        let m = comprobar("falsa a propósito", 10_000, gen, |v| {
            exigir(*v < 990, "llegó a 990")
        })
        .unwrap_err();
        let semilla: u64 = m
            .split("TRAZE_SEMILLA_CASO=")
            .nth(1)
            .and_then(|s| s.split_whitespace().next())
            .and_then(|s| s.parse().ok())
            .expect("el mensaje trae la semilla");
        assert!(gen(&mut Gen::con_semilla(semilla)) >= 990);
        assert!(m.contains("caso reducido: 990"), "{m}");
    }

    #[test]
    fn reduce_un_vector_de_mil_a_menos_de_diez() {
        let mut minimo = usize::MAX;
        let celda = std::cell::RefCell::new(&mut minimo);
        let r = comprobar(
            "vector",
            100,
            |g| g.bytes(1000),
            |v| {
                if v.iter().filter(|b| **b > 200).count() >= 3 {
                    let mut c = celda.borrow_mut();
                    **c = (**c).min(v.len());
                    return Err("tres valores altos".into());
                }
                Ok(())
            },
        );
        assert!(r.is_err());
        assert!(minimo < 10, "quedó en {minimo}");
    }
}
