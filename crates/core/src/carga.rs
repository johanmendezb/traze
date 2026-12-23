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
}

impl VersionAlgoritmo {
    /// Con la que se marca hoy.
    pub const ACTUAL: Self = Self::V2;
    /// Las que el detector prueba, en orden.
    pub const SOPORTADAS: &'static [Self] = &[Self::V2, Self::V1];

    pub fn numero(self) -> u16 {
        match self {
            Self::V1 => 1,
            Self::V2 => 2,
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
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn version_desconocida_da_error_tipado() {
        assert_eq!(VersionAlgoritmo::try_from(1).unwrap(), VersionAlgoritmo::V1);
        assert_eq!(VersionAlgoritmo::try_from(2).unwrap(), VersionAlgoritmo::V2);
        for n in [0u16, 3, 999] {
            assert!(matches!(
                VersionAlgoritmo::try_from(n),
                Err(Error::VersionDesconocida(m)) if m == n
            ));
        }
    }
}
