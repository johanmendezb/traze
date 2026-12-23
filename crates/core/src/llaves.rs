//! Llaves por cliente y token opaco del comprador.
//!
//! El motor nunca sabe quién es el comprador: recibe un token opaco y lo devuelve al detectar.
//! Cada cliente tiene su propia llave; las huellas de dos clientes son independientes.
//! Las llaves nunca se escriben en el repositorio (ver DEC-011).
//!
//! Derivación: SipHash-2-4 escrito a mano, dos veces, una con cada mitad de 16 bytes de la llave,
//! con un byte de dominio distinto delante del mensaje, y las dos salidas combinadas con XOR.
//! SipHash es una función pseudoaleatoria con llave diseñada para mensajes cortos; el XOR de dos instancias con llaves independientes sigue siendo
//! pseudoaleatorio si cualquiera de las dos lo es, y así se usan los 32 bytes de la llave.

/// Llave secreta de un cliente. Deriva semillas de ensanchado, plantilla y código de Tardos.
#[derive(Clone)]
pub struct LlaveCliente([u8; 32]);

impl LlaveCliente {
    pub fn desde_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Lee una llave escrita como 64 caracteres hexadecimales (se ignoran espacios y saltos).
    pub fn desde_hex(texto: &str) -> crate::Resultado<Self> {
        let limpio: Vec<u8> = texto.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
        if limpio.len() != 64 {
            return Err(crate::Error::FormatoInvalido(
                "la llave debe tener 64 caracteres hexadecimales".into(),
            ));
        }
        let mut out = [0u8; 32];
        for (i, par) in limpio.chunks_exact(2).enumerate() {
            let s = std::str::from_utf8(par).map_err(|_| {
                crate::Error::FormatoInvalido("llave con caracteres no válidos".into())
            })?;
            out[i] = u8::from_str_radix(s, 16).map_err(|_| {
                crate::Error::FormatoInvalido("llave con caracteres no hexadecimales".into())
            })?;
        }
        Ok(Self(out))
    }

    /// Deriva una semilla de 64 bits para un propósito y un contenido dados.
    pub fn derivar(&self, proposito: &str, contenido: u64) -> u64 {
        let mut msg = Vec::with_capacity(proposito.len() + 9);
        msg.extend_from_slice(proposito.as_bytes());
        msg.push(0xFF); // separador: ningún texto UTF-8 válido contiene 0xFF
        msg.extend_from_slice(&contenido.to_le_bytes());
        let k = &self.0;
        // Un byte de dominio distinto por mitad: si las dos mitades fueran iguales, el XOR de dos
        // llamadas idénticas daría cero.
        let mut m0 = vec![0u8];
        m0.extend_from_slice(&msg);
        let mut m1 = vec![1u8];
        m1.extend_from_slice(&msg);
        let a = siphash24(le64(&k[0..8]), le64(&k[8..16]), &m0);
        let b = siphash24(le64(&k[16..24]), le64(&k[24..32]), &m1);
        a ^ b
    }
}

fn le64(b: &[u8]) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(b);
    u64::from_le_bytes(a)
}

#[inline]
fn ronda(v: &mut [u64; 4]) {
    v[0] = v[0].wrapping_add(v[1]);
    v[1] = v[1].rotate_left(13);
    v[1] ^= v[0];
    v[0] = v[0].rotate_left(32);
    v[2] = v[2].wrapping_add(v[3]);
    v[3] = v[3].rotate_left(16);
    v[3] ^= v[2];
    v[0] = v[0].wrapping_add(v[3]);
    v[3] = v[3].rotate_left(21);
    v[3] ^= v[0];
    v[2] = v[2].wrapping_add(v[1]);
    v[1] = v[1].rotate_left(17);
    v[1] ^= v[2];
    v[2] = v[2].rotate_left(32);
}

/// SipHash-2-4 (Aumasson y Bernstein) con llave `(k0, k1)`.
pub fn siphash24(k0: u64, k1: u64, msg: &[u8]) -> u64 {
    let mut v = [
        k0 ^ 0x736f_6d65_7073_6575,
        k1 ^ 0x646f_7261_6e64_6f6d,
        k0 ^ 0x6c79_6765_6e65_7261,
        k1 ^ 0x7465_6462_7974_6573,
    ];
    let trozos = msg.chunks_exact(8);
    let resto = trozos.remainder();
    for t in trozos {
        let m = le64(t);
        v[3] ^= m;
        ronda(&mut v);
        ronda(&mut v);
        v[0] ^= m;
    }
    let mut ultimo = [0u8; 8];
    ultimo[..resto.len()].copy_from_slice(resto);
    let m = le64(&ultimo) | ((msg.len() as u64 & 0xFF) << 56);
    v[3] ^= m;
    ronda(&mut v);
    ronda(&mut v);
    v[0] ^= m;
    v[2] ^= 0xFF;
    for _ in 0..4 {
        ronda(&mut v);
    }
    v[0] ^ v[1] ^ v[2] ^ v[3]
}

impl std::fmt::Debug for LlaveCliente {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LlaveCliente(**oculta**)")
    }
}

/// Token opaco del comprador. Solo la plataforma cliente sabe a quién corresponde.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TokenComprador(pub String);

#[cfg(test)]
mod pruebas {
    use super::*;

    fn llave_ref() -> (u64, u64) {
        let k: Vec<u8> = (0u8..16).collect();
        (le64(&k[0..8]), le64(&k[8..16]))
    }

    #[test]
    fn vectores_de_referencia_siphash() {
        let (k0, k1) = llave_ref();
        // Vectores publicados con el artículo de SipHash (llave 00..0f, mensaje 00..n-1).
        assert_eq!(siphash24(k0, k1, &[]), 0x726f_db47_dd0e_0e31);
        let m: Vec<u8> = (0u8..15).collect();
        assert_eq!(siphash24(k0, k1, &m), 0xa129_ca61_49be_45e5);
    }

    #[test]
    fn derivar_depende_de_todo() {
        let a = LlaveCliente::desde_bytes([1; 32]);
        let mut otra = [1u8; 32];
        otra[31] = 2;
        let b = LlaveCliente::desde_bytes(otra);
        assert_ne!(a.derivar("x", 0), b.derivar("x", 0));
        assert_ne!(a.derivar("x", 0), a.derivar("y", 0));
        assert_ne!(a.derivar("x", 0), a.derivar("x", 1));
        assert_eq!(a.derivar("x", 7), a.derivar("x", 7));
        assert_ne!(a.derivar("x", 0), 0);
    }

    #[test]
    fn hex_ida_y_errores() {
        let t = "00".repeat(31) + "ff";
        assert!(LlaveCliente::desde_hex(&t).is_ok());
        assert!(LlaveCliente::desde_hex("abc").is_err());
        assert!(LlaveCliente::desde_hex(&"zz".repeat(32)).is_err());
    }

    #[test]
    fn debug_no_imprime_la_llave() {
        let a = LlaveCliente::desde_bytes([0xAB; 32]);
        assert!(!format!("{a:?}").contains("171"));
    }
}
