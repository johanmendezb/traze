//! Capa visible (DEC-010): el texto del comprador en una banda de la imagen. Disuade y se quita con un
//! recorte, así que no prueba nada.
//!
//! La tipografía es un mapa de bits propio de 5x8, dibujado para este archivo. No hay fuentes externas.

use crate::{Error, Resultado};

/// Columnas y filas de una letra. La última fila es para los rasgos que bajan de la línea.
const COLUMNAS: usize = 5;
const FILAS: usize = 8;
/// Columnas que ocupa cada letra contando la separación.
const PASO: usize = COLUMNAS + 1;
/// Letras que admite el texto.
pub(crate) const LARGO_MAXIMO: usize = 64;
/// Opacidad del texto y de su contorno, de 0 a 256.
const OPACIDAD: u32 = 150;

/// Dónde va la banda con el texto.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Posicion {
    #[default]
    Abajo,
    Centro,
    Arriba,
}

/// Rectángulo que ocupa el texto con su contorno, en píxeles: x, y, ancho y alto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caja {
    pub(crate) x: u32,
    pub y: u32,
    pub ancho: u32,
    pub alto: u32,
}

/// Cada fila son 5 bits, el de más peso a la izquierda.
#[rustfmt::skip]
fn letra(c: char) -> Option<[u8; FILAS]> {
    Some(match c {
        ' ' => [0; 8],
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11, 0],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E, 0],
        'C' => [0x0F, 0x10, 0x10, 0x10, 0x10, 0x10, 0x0F, 0],
        'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E, 0],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F, 0],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10, 0],
        'G' => [0x0F, 0x10, 0x10, 0x17, 0x11, 0x11, 0x0F, 0],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11, 0],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E, 0],
        'J' => [0x03, 0x01, 0x01, 0x01, 0x01, 0x11, 0x0E, 0],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11, 0],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F, 0],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11, 0],
        'N' => [0x11, 0x19, 0x15, 0x15, 0x13, 0x11, 0x11, 0],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E, 0],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10, 0],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D, 0],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11, 0],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E, 0],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E, 0],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04, 0],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11, 0],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11, 0],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04, 0],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F, 0],
        'a' => [0x00, 0x00, 0x0E, 0x01, 0x0F, 0x11, 0x0F, 0],
        'b' => [0x10, 0x10, 0x1E, 0x11, 0x11, 0x11, 0x1E, 0],
        'c' => [0x00, 0x00, 0x0F, 0x10, 0x10, 0x10, 0x0F, 0],
        'd' => [0x01, 0x01, 0x0F, 0x11, 0x11, 0x11, 0x0F, 0],
        'e' => [0x00, 0x00, 0x0E, 0x11, 0x1F, 0x10, 0x0F, 0],
        'f' => [0x06, 0x08, 0x1E, 0x08, 0x08, 0x08, 0x08, 0],
        'g' => [0x00, 0x00, 0x0F, 0x11, 0x11, 0x0F, 0x01, 0x0E],
        'h' => [0x10, 0x10, 0x1E, 0x11, 0x11, 0x11, 0x11, 0],
        'i' => [0x04, 0x00, 0x0C, 0x04, 0x04, 0x04, 0x0E, 0],
        'j' => [0x02, 0x00, 0x06, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'k' => [0x10, 0x10, 0x12, 0x14, 0x18, 0x14, 0x12, 0],
        'l' => [0x0C, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E, 0],
        'm' => [0x00, 0x00, 0x1A, 0x15, 0x15, 0x15, 0x15, 0],
        'n' => [0x00, 0x00, 0x1E, 0x11, 0x11, 0x11, 0x11, 0],
        'o' => [0x00, 0x00, 0x0E, 0x11, 0x11, 0x11, 0x0E, 0],
        'p' => [0x00, 0x00, 0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10],
        'q' => [0x00, 0x00, 0x0F, 0x11, 0x11, 0x0F, 0x01, 0x01],
        'r' => [0x00, 0x00, 0x16, 0x18, 0x10, 0x10, 0x10, 0],
        's' => [0x00, 0x00, 0x0F, 0x10, 0x0E, 0x01, 0x1E, 0],
        't' => [0x08, 0x08, 0x1E, 0x08, 0x08, 0x08, 0x06, 0],
        'u' => [0x00, 0x00, 0x11, 0x11, 0x11, 0x11, 0x0F, 0],
        'v' => [0x00, 0x00, 0x11, 0x11, 0x11, 0x0A, 0x04, 0],
        'w' => [0x00, 0x00, 0x11, 0x11, 0x15, 0x15, 0x0A, 0],
        'x' => [0x00, 0x00, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0],
        'y' => [0x00, 0x00, 0x11, 0x11, 0x11, 0x0F, 0x01, 0x0E],
        'z' => [0x00, 0x00, 0x1F, 0x02, 0x04, 0x08, 0x1F, 0],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E, 0],
        '1' => [0x04, 0x0C, 0x14, 0x04, 0x04, 0x04, 0x1F, 0],
        '2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F, 0],
        '3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E, 0],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02, 0],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E, 0],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E, 0],
        '7' => [0x1F, 0x01, 0x02, 0x02, 0x04, 0x04, 0x04, 0],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E, 0],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C, 0],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C, 0],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x04, 0x08],
        ':' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00, 0],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00, 0],
        '_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00, 0],
        '/' => [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10, 0],
        '#' => [0x0A, 0x0A, 0x1F, 0x0A, 0x1F, 0x0A, 0x0A, 0],
        '@' => [0x0E, 0x11, 0x17, 0x15, 0x17, 0x10, 0x0F, 0],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02, 0],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08, 0],
        '\'' => [0x04, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00, 0],
        '&' => [0x0C, 0x12, 0x14, 0x08, 0x15, 0x12, 0x0D, 0],
        _ => return None,
    })
}

/// Las vocales con tilde y la eñe se dibujan sin su signo.
fn sin_tilde(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'ñ' => 'n',
        'Ñ' => 'N',
        'ç' => 'c',
        'Ç' => 'C',
        c => c,
    }
}

fn letras(texto: &str) -> Resultado<Vec<[u8; FILAS]>> {
    let mal = |m: String| Err(Error::FormatoInvalido(m));
    let t = texto.trim();
    if t.is_empty() {
        return mal("el texto visible está vacío".into());
    }
    if t.chars().count() > LARGO_MAXIMO {
        return mal(format!("el texto visible pasa de {LARGO_MAXIMO} letras"));
    }
    let l: Option<Vec<_>> = t.chars().map(|c| letra(sin_tilde(c))).collect();
    l.ok_or_else(|| {
        Error::FormatoInvalido(
            "el texto visible solo admite letras latinas, números y . , : - _ + / # @ ( ) ' &"
                .into(),
        )
    })
}

/// Escribe el texto centrado en su banda, en blanco con contorno negro para que se lea sobre cualquier
/// fondo. Devuelve el rectángulo que ocupó.
pub fn escribir(img: &mut image::RgbImage, texto: &str, posicion: Posicion) -> Resultado<Caja> {
    let letras = letras(texto)?;
    let (w, h) = (img.width() as usize, img.height() as usize);
    let columnas = letras.len() * PASO - 1;
    // Una unidad por cada 200 píxeles del lado corto; menos si el texto no cabe. El contorno ocupa una
    // unidad a cada lado.
    let cabe = (w / (columnas + 2)).min(h / (2 * (FILAS + 2)));
    let u = (w.min(h) / 200).max(1).min(cabe);
    if u == 0 {
        return Err(Error::Dimensiones(
            "el texto visible no cabe en la imagen".into(),
        ));
    }
    let (ancho, alto) = ((columnas + 2) * u, (FILAS + 2) * u);
    let x0 = (w - ancho) / 2;
    let margen = (h - alto).min(alto / 2);
    let y0 = match posicion {
        Posicion::Arriba => margen,
        Posicion::Centro => (h - alto) / 2,
        Posicion::Abajo => h - alto - margen,
    };
    // Unidad encendida, en coordenadas de la caja sin contorno.
    let tinta = |c: isize, f: isize| {
        if c < 0 || f < 0 || c as usize >= columnas || f as usize >= FILAS {
            return false;
        }
        let (c, f) = (c as usize, f as usize);
        c % PASO < COLUMNAS && letras[c / PASO][f] >> (COLUMNAS - 1 - c % PASO) & 1 == 1
    };
    for f in 0..FILAS + 2 {
        for c in 0..columnas + 2 {
            let (i, j) = (c as isize - 1, f as isize - 1);
            let color = if tinta(i, j) {
                255
            } else if (-1..=1).any(|a| (-1..=1).any(|b| tinta(i + a, j + b))) {
                0
            } else {
                continue;
            };
            for y in y0 + f * u..y0 + (f + 1) * u {
                for x in x0 + c * u..x0 + (c + 1) * u {
                    for v in img.get_pixel_mut(x as u32, y as u32).0.iter_mut() {
                        *v = ((*v as u32 * (256 - OPACIDAD) + color * OPACIDAD) >> 8) as u8;
                    }
                }
            }
        }
    }
    Ok(Caja {
        x: x0 as u32,
        y: y0 as u32,
        ancho: ancho as u32,
        alto: alto as u32,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn gris(w: u32, h: u32) -> image::RgbImage {
        image::RgbImage::from_pixel(w, h, image::Rgb([128; 3]))
    }

    /// Lee de vuelta las letras desde los píxeles, y nada cambia fuera de la caja.
    #[test]
    fn el_texto_queda_en_la_banda_y_se_lee_en_los_pixeles() {
        for (posicion, desde, hasta) in [
            (Posicion::Arriba, 0, 170),
            (Posicion::Centro, 170, 330),
            (Posicion::Abajo, 330, 500),
        ] {
            let texto = "Ana_07";
            let mut m = gris(600, 500);
            let c = escribir(&mut m, texto, posicion).unwrap();
            assert!(c.y >= desde && c.y + c.alto <= hasta, "{posicion:?} {c:?}");
            for (x, y, p) in m.enumerate_pixels() {
                let dentro = (c.x..c.x + c.ancho).contains(&x) && (c.y..c.y + c.alto).contains(&y);
                assert!(dentro || p.0 == [128; 3], "{x},{y}");
            }
            let u = c.alto / (FILAS as u32 + 2);
            for (k, l) in texto.chars().enumerate() {
                let mut leida = [0u8; FILAS];
                for (f, fila) in leida.iter_mut().enumerate() {
                    for i in 0..COLUMNAS {
                        let x = c.x + u * (1 + k * PASO + i) as u32;
                        let encendido = m.get_pixel(x, c.y + u * (1 + f as u32))[0] > 128;
                        *fila = *fila << 1 | encendido as u8;
                    }
                }
                assert_eq!(leida, letra(l).unwrap(), "{l}");
            }
        }
    }

    #[test]
    fn las_letras_son_distintas_y_caben() {
        let mut vistas = std::collections::HashMap::new();
        for c in (' '..='~').filter(|c| letra(*c).is_some()) {
            let l = letra(c).unwrap();
            assert!(l.iter().all(|f| *f < 32), "{c}");
            assert_eq!(vistas.insert(l, c), None, "{c} repetida");
        }
        for c in ('a'..='z').chain('A'..='Z').chain('0'..='9') {
            assert!(letra(c).is_some(), "{c}");
        }
    }

    #[test]
    fn rechaza_lo_que_no_puede_dibujar() {
        let mut m = gris(300, 300);
        let largo = "a".repeat(LARGO_MAXIMO + 1);
        for t in ["", "   ", "a\nb", "\u{1F600}", largo.as_str()] {
            assert!(escribir(&mut m, t, Posicion::Abajo).is_err(), "{t:?}");
        }
        assert!(escribir(&mut gris(40, 300), "demasiado largo", Posicion::Abajo).is_err());
        assert!(escribir(&mut gris(300, 19), "a", Posicion::Abajo).is_err());
        assert_eq!(m, gris(300, 300));
        assert!(escribir(&mut m, "Muñoz é", Posicion::Abajo).is_ok());
    }
}
