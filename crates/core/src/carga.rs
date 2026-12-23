//! Formato de carga versionado (DEC-015). Especificación en `docs/tecnico/FORMATO-DE-CARGA.md`.
//!
//! La versión del algoritmo y el identificador de la llave no gastan bits del código corrector:
//! van ligados a la derivación de las semillas. El detector los prueba como hipótesis y sube el
//! umbral según cuántas prueba (Bonferroni, `ecc::umbral`).

use crate::{Error, Resultado};

/// Versiones del algoritmo. Cada una fija banda, mosaico, código, máscara y derivación.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum VersionAlgoritmo {
    /// H1: 12 frecuencias medias, mosaico de 32x32 bloques, código [512, 10, 240].
    V1,
    /// H2: la de H1 con una cuarta parte de los bloques dedicada a la plantilla de sincronización y
    /// frecuencias activas anidadas.
    V2,
    /// H3: la de H2 con una palabra de Tardos de 600 posiciones en lugar del código corrector.
    V3,
}

impl VersionAlgoritmo {
    /// Con la que se marca hoy.
    pub const ACTUAL: Self = Self::V3;
    /// Las que el detector prueba, en orden.
    pub const SOPORTADAS: &'static [Self] = &[Self::V3, Self::V2, Self::V1];
    /// Las que tienen plantilla y se detectan sin el original. Comparten la misma, así que la geometría
    /// se busca una sola vez.
    pub const CIEGAS: &'static [Self] = &[Self::V3, Self::V2];

    pub fn numero(self) -> u16 {
        match self {
            Self::V1 => 1,
            Self::V2 => 2,
            Self::V3 => 3,
        }
    }
}

impl TryFrom<u16> for VersionAlgoritmo {
    type Error = Error;
    fn try_from(n: u16) -> Resultado<Self> {
        Self::SOPORTADAS
            .iter()
            .copied()
            .find(|v| v.numero() == n)
            .ok_or(Error::VersionDesconocida(n))
    }
}

/// Identificador corto, no secreto, de una llave de cliente (DEC-018).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdLlave(pub u8);

/// Identificador del contenido marcado: separa las huellas de dos archivos del mismo cliente.
///
/// Es SHA-256 de los bytes del archivo original, no de sus píxeles: un cambio de redondeo en el
/// decodificador no puede dejar sin detección lo ya entregado.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IdContenido(pub [u8; 32]);

impl IdContenido {
    pub fn de_bytes(archivo: &[u8]) -> Self {
        Self(crate::sha256::sha256(archivo))
    }

    pub fn a_hex(&self) -> String {
        crate::sha256::hex(&self.0)
    }

    /// Lee 64 caracteres hexadecimales.
    pub fn desde_hex(texto: &str) -> Resultado<Self> {
        let mal = || {
            Error::FormatoInvalido(
                "el identificador de contenido debe tener 64 caracteres hexadecimales".into(),
            )
        };
        let t = texto.trim();
        if t.len() != 64 || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(mal());
        }
        let mut b = [0u8; 32];
        for (i, v) in b.iter_mut().enumerate() {
            *v = u8::from_str_radix(&t[2 * i..2 * i + 2], 16).map_err(|_| mal())?;
        }
        Ok(Self(b))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn version_desconocida_da_error_tipado() {
        assert_eq!(VersionAlgoritmo::try_from(1).unwrap(), VersionAlgoritmo::V1);
        assert_eq!(VersionAlgoritmo::try_from(2).unwrap(), VersionAlgoritmo::V2);
        assert_eq!(VersionAlgoritmo::try_from(3).unwrap(), VersionAlgoritmo::V3);
        for n in [0u16, 4, 999] {
            assert!(matches!(
                VersionAlgoritmo::try_from(n),
                Err(Error::VersionDesconocida(m)) if m == n
            ));
        }
    }

    #[test]
    fn contenido_en_hexadecimal_ida_y_vuelta() {
        let c = IdContenido::de_bytes(b"archivo");
        assert_eq!(IdContenido::desde_hex(&c.a_hex()).unwrap(), c);
        for malo in ["", "abc", &"zz".repeat(32), &"é".repeat(32)] {
            assert!(IdContenido::desde_hex(malo).is_err(), "{malo}");
        }
    }
}
