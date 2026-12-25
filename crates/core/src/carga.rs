//! Formato de carga versionado (DEC-015). Especificación en `docs/tecnico/FORMATO-DE-CARGA.md`.
//!
//! La versión del algoritmo y el identificador de la llave no gastan bits del código corrector:
//! van ligados a la derivación de las semillas. El detector los prueba como hipótesis y sube el
//! umbral según cuántas prueba (Bonferroni, `ecc::umbral`).

use crate::{
    mascara::{Perfil, PERFIL_V1, PERFIL_V2, PERFIL_V4},
    Error, Resultado,
};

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
    /// H5: la de H3 con la huella a escala de la imagen (`celda`) y los bloques planos en una sola
    /// frecuencia, para resistir reducción y compresión juntas.
    V4,
}

/// Lado largo, en píxeles, hasta el que cada unidad de la huella mide un píxel.
pub const LADO_DE_CELDA: usize = 1400;
/// Lado corto mínimo de la imagen en unidades: por debajo no se agranda más la celda.
const CORTO_MINIMO: usize = 256;

impl VersionAlgoritmo {
    /// Con la que se marca hoy.
    pub const ACTUAL: Self = Self::V4;
    /// Las que el detector prueba, en orden. La 1 y la 2 ya no se leen (DEC-029): su código es público, y una
    /// coalición de dos podía fabricar con él una copia que acusara a un inocente. Se siguen escribiendo
    /// solo para comprobar que no acusan.
    pub const SOPORTADAS: &'static [Self] = &[Self::V4, Self::V3];
    /// Las que se detectan sin el original, agrupadas por plantilla: la geometría se busca una sola vez
    /// por grupo.
    pub const CIEGAS: &'static [&'static [Self]] = &[&[Self::V4], &[Self::V3]];
    /// Versiones que cuenta el umbral de imagen con el original y sin él. Son más de las que se prueban: al
    /// retirar la 1 y la 2 no se bajó el umbral, así que la cota real es más baja que la anunciada.
    pub const CONTADAS: usize = 4;
    pub const CIEGAS_CONTADAS: usize = 3;

    pub fn es_ciega(self) -> bool {
        Self::CIEGAS.iter().any(|g| g.contains(&self))
    }

    /// Máscara y orden de frecuencias.
    pub fn perfil(self) -> &'static Perfil {
        match self {
            Self::V1 => &PERFIL_V1,
            Self::V2 | Self::V3 => &PERFIL_V2,
            Self::V4 => &PERFIL_V4,
        }
    }

    /// Píxeles por unidad de la huella en una imagen de ese tamaño. Una app reduce una foto grande a un
    /// lado largo fijo, así que la huella se escribe a la escala que tendrá la copia y no a la del
    /// archivo. Hasta la versión 3 siempre es 1.
    pub fn celda(self, ancho: usize, alto: usize) -> usize {
        if self != Self::V4 {
            return 1;
        }
        let (largo, corto) = (ancho.max(alto), ancho.min(alto));
        largo
            .div_ceil(LADO_DE_CELDA)
            .min(corto / CORTO_MINIMO)
            .max(1)
    }

    pub fn numero(self) -> u16 {
        match self {
            Self::V1 => 1,
            Self::V2 => 2,
            Self::V3 => 3,
            Self::V4 => 4,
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
        assert_eq!(VersionAlgoritmo::try_from(3).unwrap(), VersionAlgoritmo::V3);
        assert_eq!(VersionAlgoritmo::try_from(4).unwrap(), VersionAlgoritmo::V4);
        for n in [0u16, 1, 2, 5, 999] {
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

    #[test]
    fn la_celda_crece_con_la_imagen() {
        let c = |w, h| VersionAlgoritmo::V4.celda(w, h);
        assert_eq!((c(256, 256), c(1080, 1350), c(1400, 900)), (1, 1, 1));
        assert_eq!((c(1920, 1080), c(4000, 3000), c(3000, 4000)), (2, 3, 3));
        // Una panorámica baja conserva 256 unidades de alto.
        assert_eq!((c(6000, 600), c(6000, 200), c(0, 0)), (2, 1, 1));
        assert_eq!(VersionAlgoritmo::V3.celda(4000, 3000), 1);
        let n: usize = VersionAlgoritmo::CIEGAS.iter().map(|g| g.len()).sum();
        assert!(n <= VersionAlgoritmo::CIEGAS_CONTADAS);
        assert!(VersionAlgoritmo::SOPORTADAS.len() <= VersionAlgoritmo::CONTADAS);
    }
}
