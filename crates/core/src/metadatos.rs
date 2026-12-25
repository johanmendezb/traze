//! Capa de metadatos (DEC-010): una referencia opaca en un campo de texto PNG o en un comentario JPEG,
//! escritos a mano. Cualquier recompresión la borra, así que solo ahorra trabajo y no prueba nada.
//!
//! El texto es `traze v=VERSIÓN k=ID_DE_LLAVE r=REFERENCIA`. La referencia es un HMAC con la llave del
//! cliente: sin ella no se sabe a qué comprador corresponde, ni si dos archivos son del mismo.

use crate::{carga::IdLlave, llaves::REFERENCIA_BYTES, Error, Resultado};

const FIRMA_PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
/// Palabra clave del campo tEXt. En JPEG va al principio del comentario.
const CLAVE: &str = "traze";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Metadato {
    pub version: u16,
    pub id_llave: IdLlave,
    pub referencia: [u8; REFERENCIA_BYTES],
}

impl Metadato {
    fn texto(&self) -> String {
        format!(
            "v={} k={} r={}",
            self.version,
            self.id_llave.0,
            self.referencia_hex()
        )
    }

    pub fn referencia_hex(&self) -> String {
        self.referencia.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn de_texto(t: &[u8]) -> Option<Self> {
        let mut p = std::str::from_utf8(t).ok()?.split(' ');
        let version = p.next()?.strip_prefix("v=")?.parse().ok()?;
        let id_llave = IdLlave(p.next()?.strip_prefix("k=")?.parse().ok()?);
        let hex = p.next()?.strip_prefix("r=")?;
        if hex.len() != 2 * REFERENCIA_BYTES || !hex.is_ascii() || p.next().is_some() {
            return None;
        }
        let mut referencia = [0; REFERENCIA_BYTES];
        for (i, b) in referencia.iter_mut().enumerate() {
            *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
        }
        Some(Self {
            version,
            id_llave,
            referencia,
        })
    }
}

/// CRC-32 de PNG (ISO 3309).
fn crc(partes: &[&[u8]]) -> u32 {
    !partes.iter().flat_map(|p| p.iter()).fold(!0u32, |c, b| {
        (0..8).fold(c ^ *b as u32, |c, _| {
            (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg())
        })
    })
}

/// Inserta el metadato en un PNG o un JPEG ya codificado, sin tocar los píxeles.
pub fn escribir(archivo: &[u8], m: &Metadato) -> Resultado<Vec<u8>> {
    let (corte, segmento) = if archivo.starts_with(FIRMA_PNG) {
        // Después de IHDR, que siempre es el primer trozo y mide 25 bytes.
        let mut datos = CLAVE.as_bytes().to_vec();
        datos.push(0);
        datos.extend_from_slice(m.texto().as_bytes());
        let mut s = (datos.len() as u32).to_be_bytes().to_vec();
        s.extend_from_slice(b"tEXt");
        s.extend_from_slice(&datos);
        s.extend_from_slice(&crc(&[b"tEXt", &datos]).to_be_bytes());
        (FIRMA_PNG.len() + 25, s)
    } else if archivo.starts_with(&[0xFF, 0xD8]) {
        // Después de APP0, que JFIF exige justo detrás del inicio.
        let mut corte = 2;
        if archivo.get(2..4) == Some(&[0xFF, 0xE0]) {
            let largo = archivo
                .get(4..6)
                .map_or(0, |l| usize::from(l[0]) << 8 | usize::from(l[1]));
            corte += 2 + largo;
        }
        let datos = format!("{CLAVE} {}", m.texto());
        let mut s = vec![0xFF, 0xFE];
        s.extend_from_slice(&(datos.len() as u16 + 2).to_be_bytes());
        s.extend_from_slice(datos.as_bytes());
        (corte, s)
    } else {
        return Err(Error::NoSoportado(
            "los metadatos solo se escriben en PNG y JPEG".into(),
        ));
    };
    if archivo.len() < corte {
        return Err(Error::FormatoInvalido("el archivo está incompleto".into()));
    }
    let mut v = Vec::with_capacity(archivo.len() + segmento.len());
    v.extend_from_slice(&archivo[..corte]);
    v.extend_from_slice(&segmento);
    v.extend_from_slice(&archivo[corte..]);
    Ok(v)
}

/// Busca el metadato. La entrada no es de fiar: solo recorre segmentos dentro del archivo.
pub fn leer(archivo: &[u8]) -> Option<Metadato> {
    if archivo.starts_with(FIRMA_PNG) {
        leer_png(archivo)
    } else if archivo.starts_with(&[0xFF, 0xD8]) {
        leer_jpeg(archivo)
    } else {
        None
    }
}

fn leer_png(a: &[u8]) -> Option<Metadato> {
    let mut i = FIRMA_PNG.len();
    loop {
        let largo = u32::from_be_bytes(a.get(i..i + 4)?.try_into().ok()?) as usize;
        let tipo = a.get(i + 4..i + 8)?;
        let datos = a.get(i + 8..(i + 8).checked_add(largo)?)?;
        if tipo == b"tEXt" {
            let campo = (datos.strip_prefix(CLAVE.as_bytes())).and_then(|d| d.strip_prefix(&[0]));
            if let Some(m) = campo.and_then(Metadato::de_texto) {
                return Some(m);
            }
        }
        i += 12 + largo;
    }
}

fn leer_jpeg(a: &[u8]) -> Option<Metadato> {
    let mut i = 2;
    loop {
        let marca = a.get(i..i + 2)?;
        // Al llegar a los datos comprimidos ya no hay más segmentos que mirar.
        if marca[0] != 0xFF || marca[1] == 0xDA || marca[1] == 0xD9 {
            return None;
        }
        let l = a.get(i + 2..i + 4)?;
        let largo = usize::from(l[0]) << 8 | usize::from(l[1]);
        let datos = a.get(i + 4..i + 2 + largo.max(2))?;
        if marca[1] == 0xFE {
            let campo = (datos.strip_prefix(CLAVE.as_bytes())).and_then(|d| d.strip_prefix(b" "));
            if let Some(m) = campo.and_then(Metadato::de_texto) {
                return Some(m);
            }
        }
        i += 2 + largo.max(2);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{
        archivo::{codificar, Formato},
        propiedad,
        prueba::exigir,
    };

    fn metadato() -> Metadato {
        Metadato {
            version: 4,
            id_llave: IdLlave(200),
            referencia: std::array::from_fn(|i| (i * 17) as u8),
        }
    }

    fn archivo(f: Formato) -> Vec<u8> {
        let img = image::RgbImage::from_fn(40, 30, |x, y| image::Rgb([x as u8, y as u8, 9]));
        codificar(&image::DynamicImage::ImageRgb8(img), f).unwrap()
    }

    #[test]
    fn se_lee_de_vuelta_y_los_pixeles_no_cambian() {
        for f in [Formato::Png, Formato::Jpeg] {
            let limpio = archivo(f);
            assert_eq!(leer(&limpio), None);
            let con = escribir(&limpio, &metadato()).unwrap();
            assert_eq!(leer(&con), Some(metadato()));
            assert_eq!(
                image::load_from_memory(&con).unwrap(),
                image::load_from_memory(&limpio).unwrap()
            );
        }
        assert!(matches!(
            escribir(&archivo(Formato::Webp), &metadato()),
            Err(Error::NoSoportado(_))
        ));
        assert!(escribir(FIRMA_PNG, &metadato()).is_err());
        assert!(escribir(&[0xFF, 0xD8, 0xFF, 0xE0, 0xFF, 0xFF], &metadato()).is_err());
    }

    /// Valor conocido: el CRC del trozo IEND vacío.
    #[test]
    fn crc_conocido() {
        assert_eq!(crc(&[b"IEND"]), 0xAE42_6082);
    }

    /// Un archivo dañado puede perder el metadato, pero no colgar ni tumbar al lector.
    #[test]
    fn entradas_mutadas_no_entran_en_panico() {
        let bases = [Formato::Png, Formato::Jpeg]
            .map(|f| escribir(&archivo(f), &metadato()).unwrap()[..200].to_vec());
        propiedad!(
            "metadatos mutados",
            20_000,
            |g| {
                let mut v = bases[g.entero(0, 1) as usize].clone();
                for _ in 0..g.entero(1, 4) {
                    let i = g.entero(0, v.len() as u64 - 1) as usize;
                    v[i] = g.entero(0, 255) as u8;
                }
                v.truncate(g.entero(0, 200) as usize);
                v
            },
            |v: &Vec<u8>| {
                let _ = leer(v);
                exigir(true, "")
            }
        );
    }
}
