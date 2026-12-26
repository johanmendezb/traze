//! Límites de entrada antes de decodificar (DEC-024): se lee la cabecera, se comprueba el tamaño
//! declarado y solo entonces se reserva memoria.

use crate::{Error, Resultado};

#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Limites {
    pub bytes: u64,
    pub lado: u32,
    pub pixeles: u64,
    /// Cuadros por clip.
    pub cuadros: u64,
}

impl Default for Limites {
    fn default() -> Self {
        Self {
            bytes: 256 << 20,
            lado: 20_000,
            pixeles: 100_000_000,
            cuadros: 54_000,
        }
    }
}

impl Limites {
    pub fn comprobar_bytes(&self, n: u64) -> Resultado<()> {
        if n > self.bytes {
            return Err(Error::Limite(format!(
                "el archivo pesa {n} bytes y el máximo es {}",
                self.bytes
            )));
        }
        Ok(())
    }

    pub(crate) fn comprobar_lados(&self, ancho: u64, alto: u64) -> Resultado<()> {
        let lado = self.lado as u64;
        if ancho > lado || alto > lado || ancho * alto > self.pixeles {
            return Err(Error::Limite(format!(
                "la entrada declara {ancho}x{alto}; el máximo es {lado} por lado y {} píxeles",
                self.pixeles
            )));
        }
        Ok(())
    }

    pub(crate) fn comprobar_cuadros(&self, n: u64) -> Resultado<()> {
        if n > self.cuadros {
            return Err(Error::Limite(format!(
                "el clip pasa de {} cuadros",
                self.cuadros
            )));
        }
        Ok(())
    }
}

type Lector<'a> = image::ImageReader<std::io::Cursor<&'a [u8]>>;

/// Lector con los límites puestos desde la cabecera: el decodificador los comprueba antes de reservar.
fn lector<'a>(bytes: &'a [u8], limites: &Limites, memoria: u64) -> Resultado<Lector<'a>> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let mut l = image::Limits::default();
    l.max_image_width = Some(limites.lado);
    l.max_image_height = Some(limites.lado);
    l.max_alloc = Some(memoria);
    r.limits(l);
    Ok(r)
}

/// Memoria para leer la cabecera, con su perfil de color.
const MEMORIA_DE_CABECERA: u64 = 16 << 20;

/// Lee solo la cabecera y comprueba peso y medidas. Devuelve ancho y alto.
pub fn comprobar_cabecera(bytes: &[u8], limites: &Limites) -> Resultado<(u32, u32)> {
    limites.comprobar_bytes(bytes.len() as u64)?;
    let fuera = |que: String| {
        Error::Limite(format!(
            "{que}; el máximo es {} por lado y {} píxeles",
            limites.lado, limites.pixeles
        ))
    };
    let (w, h) = match lector(bytes, limites, MEMORIA_DE_CABECERA)?.into_dimensions() {
        Err(image::ImageError::Limits(_)) => {
            return Err(fuera("la cabecera de la imagen pasa de los límites".into()))
        }
        r => r?,
    };
    if w > limites.lado || h > limites.lado || w as u64 * h as u64 > limites.pixeles {
        return Err(fuera(format!("la imagen declara {w}x{h}")));
    }
    Ok((w, h))
}

/// Decodifica una imagen PNG, JPEG o WebP dentro de los límites.
pub(crate) fn decodificar(bytes: &[u8], limites: &Limites) -> Resultado<image::DynamicImage> {
    comprobar_cabecera(bytes, limites)?;
    // Hasta 8 bytes por píxel (RGBA de 16 bits) más margen de trabajo del decodificador.
    Ok(lector(bytes, limites, limites.pixeles * 8 + (64 << 20))?.decode()?)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// PNG mínimo que declara `w x h` y no trae píxeles.
    fn png_mentiroso(w: u32, h: u32) -> Vec<u8> {
        fn crc(d: &[u8]) -> u32 {
            !d.iter().fold(!0u32, |c, b| {
                (0..8).fold(c ^ *b as u32, |c, _| {
                    (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg())
                })
            })
        }
        let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut ihdr = b"IHDR".to_vec();
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        for t in [ihdr, b"IDAT".to_vec(), b"IEND".to_vec()] {
            v.extend_from_slice(&(t.len() as u32 - 4).to_be_bytes());
            v.extend_from_slice(&t);
            v.extend_from_slice(&crc(&t).to_be_bytes());
        }
        v
    }

    #[test]
    fn rechaza_dimensiones_declaradas_enormes_sin_decodificar() {
        let l = Limites::default();
        for (w, h) in [(50_000, 50_000), (20_001, 10), (15_000, 15_000)] {
            let png = png_mentiroso(w, h);
            // El mejor de cinco: mide el código y no la carga de la máquina.
            let rapido = (0..5).any(|_| {
                let t = std::time::Instant::now();
                let r = decodificar(&png, &l);
                assert!(matches!(r, Err(Error::Limite(_))), "{w}x{h}: {r:?}");
                t.elapsed().as_millis() < 100
            });
            assert!(rapido);
        }
        // Dentro de los límites pero sin datos: error de imagen, no de límite.
        assert!(matches!(
            decodificar(&png_mentiroso(16, 16), &l),
            Err(Error::Imagen(_))
        ));
    }

    /// El tope de memoria al leer la cabecera no puede rechazar una imagen grande que sí cabe.
    #[test]
    fn una_imagen_grande_legitima_pasa() {
        use crate::archivo::{codificar, Formato};
        let img = image::DynamicImage::new_rgb8(8000, 5000);
        for f in [Formato::Png, Formato::Jpeg, Formato::Webp] {
            let b = codificar(&img, f).unwrap();
            let l = Limites::default();
            assert_eq!(comprobar_cabecera(&b, &l).unwrap(), (8000, 5000));
            assert_eq!(decodificar(&b, &l).unwrap().width(), 8000, "{f:?}");
        }
    }

    #[test]
    fn rechaza_archivos_pesados_y_basura() {
        let l = Limites {
            bytes: 100,
            ..Limites::default()
        };
        assert!(matches!(decodificar(&[0; 101], &l), Err(Error::Limite(_))));
        assert!(decodificar(&[0; 50], &l).is_err());
    }
}
