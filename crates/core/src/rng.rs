//! Generador pseudoaleatorio propio y determinista (xoshiro256**), sembrado por SplitMix64.
//! Se usa para las secuencias de ensanchado, el código de Tardos, el generador sintético y las
//! pruebas de propiedades. Escrito a mano para que la semilla fije todo el benchmark.

#[derive(Clone, Debug)]
pub struct Rng {
    s: [u64; 4],
}

impl Rng {
    pub fn con_semilla(semilla: u64) -> Self {
        let mut x = semilla;
        let mut s = [0u64; 4];
        for v in s.iter_mut() {
            x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            *v = z ^ (z >> 31);
        }
        Self { s }
    }

    /// Siembra el estado completo de 256 bits con una semilla ya derivada (DEC-016).
    pub(crate) fn desde_bytes(semilla: [u8; 32]) -> Self {
        let mut s = [0u64; 4];
        for (v, b) in s.iter_mut().zip(semilla.as_chunks::<8>().0) {
            *v = b.iter().rev().fold(0, |a, x| (a << 8) | *x as u64);
        }
        if s == [0; 4] {
            return Self::con_semilla(0); // el estado nulo no avanza
        }
        Self { s }
    }

    pub fn siguiente(&mut self) -> u64 {
        let r = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        r
    }

    /// Uniforme en [0, 1).
    pub fn uniforme(&mut self) -> f64 {
        (self.siguiente() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// +1 o -1 con igual probabilidad.
    pub fn signo(&mut self) -> f32 {
        if self.siguiente() & 1 == 0 {
            1.0
        } else {
            -1.0
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn misma_semilla_misma_secuencia() {
        let mut a = Rng::con_semilla(7);
        let mut b = Rng::con_semilla(7);
        for _ in 0..1000 {
            assert_eq!(a.siguiente(), b.siguiente());
        }
    }

    #[test]
    fn uniforme_en_rango() {
        let mut r = Rng::con_semilla(1);
        for _ in 0..10_000 {
            let u = r.uniforme();
            assert!((0.0..1.0).contains(&u));
        }
    }
}
