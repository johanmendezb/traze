//! Llaves por cliente y token opaco del comprador.
//!
//! El motor nunca sabe quién es el comprador: recibe un token opaco y lo devuelve al detectar.
//! Cada cliente tiene su propia llave; las huellas de dos clientes son independientes.
//! Las llaves nunca se escriben en el repositorio (ver DEC-011).
//!
//! Derivación (DEC-016): HMAC-SHA256 con la llave del cliente sobre un mensaje de campos de largo
//! fijo o con el largo por delante, así que dos entradas distintas nunca dan el mismo mensaje:
//!
//! ```text
//! largo(dominio) u8 | dominio | versión u16 LE | id de llave u8 | contenido 32 bytes |
//! largo(propósito) u8 | propósito
//! ```
//!
//! Se deriva una sola vez por imagen y propósito; los 32 bytes siembran el estado completo de
//! xoshiro256**, que solo expande.

use crate::{
    carga::{IdContenido, IdLlave, VersionAlgoritmo},
    rng::Rng,
    sha256, Error, Resultado,
};

const DOMINIO: &[u8] = b"traze/derivacion";

/// Para qué se usa una semilla. Cada propósito tiene su etiqueta de dominio fija.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Proposito {
    Espectro,
    Plantilla,
    Tardos,
}

impl Proposito {
    #[cfg(test)]
    pub(crate) const TODOS: [Self; 3] = [Self::Espectro, Self::Plantilla, Self::Tardos];

    pub(crate) fn etiqueta(self) -> &'static str {
        match self {
            Self::Espectro => "traze/espectro",
            Self::Plantilla => "traze/plantilla",
            Self::Tardos => "traze/tardos",
        }
    }
}

/// Largo de la referencia que va en los metadatos.
pub(crate) const REFERENCIA_BYTES: usize = 16;
/// Dominio aparte del de las semillas: la referencia se publica y no puede decir nada de ellas.
const DOMINIO_REFERENCIA: &[u8] = b"traze/referencia";
/// Cabecera del archivo de llave. Cambia si cambia el formato.
const CABECERA: &str = "traze1";

/// Compara en un tiempo que no depende de dónde difieren.
pub fn iguales(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let d = a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y));
    std::hint::black_box(d) == 0
}

/// 32 bytes de la entropía del sistema operativo.
#[cfg(unix)]
pub fn entropia() -> Resultado<[u8; 32]> {
    use std::io::Read;
    let mut b = [0; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b)
}

/// Llave secreta de un cliente con su identificador no secreto. Al soltarla se borran sus bytes; es un
/// borrado de mejor esfuerzo, porque el compilador pudo dejar copias en la pila.
#[derive(Clone)]
pub struct LlaveCliente {
    id: IdLlave,
    bytes: [u8; 32],
}

impl LlaveCliente {
    pub fn nueva(id: IdLlave, bytes: [u8; 32]) -> Self {
        Self { id, bytes }
    }

    /// Llave con identificador 0.
    pub fn desde_bytes(bytes: [u8; 32]) -> Self {
        Self::nueva(IdLlave(0), bytes)
    }

    pub fn id(&self) -> IdLlave {
        self.id
    }

    /// Llave nueva de la entropía del sistema.
    #[cfg(unix)]
    pub fn generar(id: IdLlave) -> Resultado<Self> {
        Ok(Self::nueva(id, entropia()?))
    }

    /// Contenido del archivo de llave, con el secreto en claro.
    pub fn a_texto(&self) -> String {
        format!("{CABECERA}:{}:{}\n", self.id.0, sha256::hex(&self.bytes))
    }

    /// Si las dos tienen el mismo secreto, aunque cambie el identificador.
    pub fn mismo_secreto(&self, otra: &Self) -> bool {
        iguales(&self.bytes, &otra.bytes)
    }

    /// Referencia opaca de un comprador en un archivo, para los metadatos (DEC-010). Sin la llave no se
    /// puede ligar a un comprador ni a otra copia suya.
    pub(crate) fn referencia(
        &self,
        contenido: &IdContenido,
        indice: u16,
    ) -> [u8; REFERENCIA_BYTES] {
        let mut m = vec![DOMINIO_REFERENCIA.len() as u8];
        m.extend_from_slice(DOMINIO_REFERENCIA);
        m.push(self.id.0);
        m.extend_from_slice(&contenido.0);
        m.extend_from_slice(&indice.to_le_bytes());
        let h = sha256::hmac_sha256(&self.bytes, &m);
        std::array::from_fn(|i| h[i])
    }

    /// Lee `[traze1:][ID:]HEX`: 64 caracteres hexadecimales con un identificador de 0 a 255 opcional por
    /// delante (0 si falta). Con cabecera, el identificador es obligatorio y una versión que no conoce se
    /// rechaza. Se ignoran espacios y saltos de línea.
    pub fn desde_texto(texto: &str) -> Resultado<Self> {
        let mal = |m: &str| Error::FormatoInvalido(m.into());
        let limpio: String = texto.chars().filter(|c| !c.is_ascii_whitespace()).collect();
        let sin_cabecera = match limpio.split_once(':') {
            Some((c, resto)) if resto.contains(':') => {
                if c != CABECERA {
                    return Err(mal("versión del archivo de llave desconocida"));
                }
                resto
            }
            _ => limpio.as_str(),
        };
        let (id, hex) = match sin_cabecera.split_once(':') {
            Some((i, h)) => (
                i.parse::<u8>()
                    .map_err(|_| mal("el identificador de la llave debe ir de 0 a 255"))?,
                h,
            ),
            None => (0, sin_cabecera),
        };
        if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(mal("la llave debe tener 64 caracteres hexadecimales"));
        }
        let mut bytes = [0u8; 32];
        for (i, b) in bytes.iter_mut().enumerate() {
            *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16)
                .map_err(|_| mal("la llave debe tener 64 caracteres hexadecimales"))?;
        }
        Ok(Self::nueva(IdLlave(id), bytes))
    }

    /// Semilla de 32 bytes para (versión, id de llave, contenido, propósito).
    pub(crate) fn derivar(
        &self,
        version: VersionAlgoritmo,
        contenido: &IdContenido,
        proposito: Proposito,
    ) -> [u8; 32] {
        let etiqueta = proposito.etiqueta().as_bytes();
        let mut m = Vec::with_capacity(96);
        m.push(DOMINIO.len() as u8);
        m.extend_from_slice(DOMINIO);
        m.extend_from_slice(&version.numero().to_le_bytes());
        m.push(self.id.0);
        m.extend_from_slice(&contenido.0);
        m.push(etiqueta.len() as u8);
        m.extend_from_slice(etiqueta);
        sha256::hmac_sha256(&self.bytes, &m)
    }

    /// Generador sembrado con [`Self::derivar`].
    pub(crate) fn rng(&self, v: VersionAlgoritmo, c: &IdContenido, p: Proposito) -> Rng {
        Rng::desde_bytes(self.derivar(v, c, p))
    }
}

impl Drop for LlaveCliente {
    fn drop(&mut self) {
        self.bytes = [0; 32];
        std::hint::black_box(&self.bytes);
    }
}

impl std::fmt::Debug for LlaveCliente {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LlaveCliente(id {}, **oculta**)", self.id.0)
    }
}

/// Token opaco del comprador. Solo la plataforma cliente sabe a quién corresponde.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TokenComprador(pub String);

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{propiedad, prueba::*};

    const V: VersionAlgoritmo = VersionAlgoritmo::V1;

    #[test]
    fn cambiar_un_byte_de_cualquier_entrada_cambia_la_semilla() {
        propiedad!(
            "derivar",
            10_000,
            |g| (
                g.bytes(64),
                (g.entero(0, 63) as usize, g.entero(1, 255) as u8)
            ),
            |(b, (i, d)): &(Vec<u8>, (usize, u8))| {
                if b.len() != 64 || *i > 63 || *d == 0 {
                    return Ok(());
                }
                let sem = |b: &[u8]| {
                    let k: [u8; 32] = b[..32].try_into().unwrap();
                    let c: [u8; 32] = b[32..].try_into().unwrap();
                    LlaveCliente::nueva(IdLlave(3), k).derivar(
                        V,
                        &IdContenido(c),
                        Proposito::Espectro,
                    )
                };
                let mut otro = b.clone();
                otro[*i] ^= d;
                exigir(
                    sem(b) != sem(&otro),
                    "misma semilla con otra llave u otro contenido",
                )?;
                exigir(sem(b) == sem(b), "no es determinista")
            }
        );
    }

    #[test]
    fn id_y_proposito_separan() {
        let c = IdContenido([9; 32]);
        let mut vistas = std::collections::HashSet::new();
        for id in 0..=255u8 {
            let k = LlaveCliente::nueva(IdLlave(id), [1; 32]);
            for p in Proposito::TODOS {
                assert!(vistas.insert(k.derivar(V, &c, p)));
            }
        }
    }

    /// Fija el formato del mensaje: si alguien lo cambia, los archivos ya marcados se pierden.
    #[test]
    fn formato_del_mensaje_congelado() {
        let mut m = vec![16u8];
        m.extend_from_slice(b"traze/derivacion");
        m.extend_from_slice(&[1, 0, 7]);
        m.extend_from_slice(&[5; 32]);
        m.push(14);
        m.extend_from_slice(b"traze/espectro");
        let k = LlaveCliente::nueva(IdLlave(7), [2; 32]);
        assert_eq!(
            k.derivar(V, &IdContenido([5; 32]), Proposito::Espectro),
            sha256::hmac_sha256(&[2; 32], &m)
        );
    }

    #[test]
    fn texto_de_la_llave() {
        let h = "00".repeat(31) + "ff";
        assert_eq!(LlaveCliente::desde_texto(&h).unwrap().id(), IdLlave(0));
        let k = LlaveCliente::desde_texto(&format!(" 12:{h}\n")).unwrap();
        assert_eq!(k.id(), IdLlave(12));
        for malo in [
            "abc",
            &"zz".repeat(32),
            &format!("256:{h}"),
            &format!(":{h}"),
            &"é".repeat(32),
        ] {
            assert!(LlaveCliente::desde_texto(malo).is_err(), "{malo}");
        }
    }

    #[test]
    fn archivo_de_llave_con_version() {
        let k = LlaveCliente::nueva(IdLlave(9), [0x5A; 32]);
        let t = k.a_texto();
        let v = LlaveCliente::desde_texto(&t).unwrap();
        assert!(v.id() == IdLlave(9) && v.mismo_secreto(&k));
        for malo in [
            t.replace("traze1", "traze2"),
            t.replace(":9:", ":"),
            format!("x{t}"),
        ] {
            assert!(LlaveCliente::desde_texto(&malo).is_err());
        }
    }

    #[cfg(unix)]
    #[test]
    fn mil_llaves_distintas() {
        let v: std::collections::HashSet<_> = (0..1000).map(|_| entropia().unwrap()).collect();
        assert_eq!(v.len(), 1000);
    }

    #[test]
    fn iguales_mira_todos_los_bytes() {
        let a = [7u8; 32];
        assert!(iguales(&a, &a));
        for i in 0..256 {
            let mut b = a;
            b[i / 8] ^= 1 << (i % 8);
            assert!(!iguales(&a, &b), "{i}");
        }
    }

    #[test]
    fn la_referencia_separa_comprador_contenido_y_llave() {
        let mut vistas = std::collections::HashSet::new();
        for k in [[1; 32], [2; 32]] {
            for id in [0, 1] {
                let k = LlaveCliente::nueva(IdLlave(id), k);
                for c in [IdContenido([3; 32]), IdContenido([4; 32])] {
                    assert!((0..1024).all(|i| vistas.insert(k.referencia(&c, i))));
                }
            }
        }
    }

    #[test]
    fn debug_no_imprime_la_llave() {
        let t = format!("{:?}", LlaveCliente::desde_bytes([0xAB; 32]));
        assert!(!t.contains("171") && !t.to_lowercase().contains("ab"));
    }
}
