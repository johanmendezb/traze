//! API de alto nivel para imágenes (JPEG, PNG y WebP con el crate `image`).

use crate::{
    color, ecc, espectro, llaves::LlaveCliente, registro, Acusado, Deteccion, Modo, PlanoY,
    Resultado, TokenComprador,
};

/// Umbral de acusación en sigmas. Con 1.024 palabras y ruido gaussiano, la probabilidad de que un
/// archivo sin la huella supere 5,5 sigma es cerca de 1.024 x 1,9e-8, unas 2 en cien mil.
pub const UMBRAL_SIGMA: f64 = 5.5;

pub fn detectar(
    sospechosa: &image::DynamicImage,
    original: Option<&image::DynamicImage>,
    modo: Modo,
    llave: &LlaveCliente,
) -> Resultado<Deteccion> {
    match modo {
        Modo::Ciego => Err(crate::Error::NoImplementado("H2: detección ciega")),
        Modo::Informado => {
            let original = original.ok_or_else(|| {
                crate::Error::FormatoInvalido("el modo informado necesita el original".into())
            })?;
            Ok(detectar_informado_rgb(
                &sospechosa.to_rgb8(),
                &original.to_rgb8(),
                llave,
            ))
        }
    }
}

fn sin_acusados(margen: f64) -> Deteccion {
    Deteccion {
        acusados: Vec::new(),
        margen_sigma: margen,
    }
}

/// Detección informada sobre RGB8: registra, realinea, resta el original degradado igual y
/// correlaciona el residuo con pesos de la máscara del original.
pub fn detectar_informado_rgb(
    sospechosa: &image::RgbImage,
    original: &image::RgbImage,
    llave: &LlaveCliente,
) -> Deteccion {
    let ys = color::luminancia(sospechosa);
    let yo = color::luminancia(original);
    let Some(g) = registro::registrar(&ys, &yo) else {
        return sin_acusados(0.0);
    };
    let a = registro::realinear(&ys, g, yo.ancho, yo.alto);
    let ref_degradada = registro::degradar(&yo, g, ys.ancho, ys.alto);
    let b = registro::realinear(&ref_degradada, g, yo.ancho, yo.alto);
    let residuo = PlanoY {
        ancho: yo.ancho,
        alto: yo.alto,
        datos: a.datos.iter().zip(&b.datos).map(|(x, y)| x - y).collect(),
    };
    let pesos = espectro::pesos_bloque(&yo, 1.0);
    let r = espectro::correlar_ponderado(&residuo, Some(&pesos), ecc::LONGITUD, llave);
    let Some(d) = ecc::decodificar_ml(&r) else {
        return sin_acusados(0.0);
    };
    let mut det = sin_acusados(d.puntaje_sigma);
    if d.puntaje_sigma >= UMBRAL_SIGMA {
        det.acusados.push(Acusado {
            token: TokenComprador(d.valor.to_string()),
            puntaje_sigma: d.puntaje_sigma,
        });
    }
    det
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{capas, rng::Rng};

    fn imagen(s: u64) -> image::RgbImage {
        let mut r = Rng::con_semilla(s);
        image::RgbImage::from_fn(128, 128, |x, y| {
            let v = 100.0
                + 50.0 * ((x as f32) / 7.0).sin() * ((y as f32) / 11.0).cos()
                + 20.0 * r.uniforme() as f32;
            let v = v as u8;
            image::Rgb([v, v.saturating_add(10), v.saturating_sub(10)])
        })
    }

    #[test]
    fn detecta_sin_ataque_y_no_acusa_limpia() {
        let o = imagen(1);
        let llave = LlaveCliente::desde_bytes([3; 32]);
        let m = capas::marcar_rgb(&o, 321, &llave);
        let d = detectar_informado_rgb(&m, &o, &llave);
        assert_eq!(d.acusados[0].token.0, "321");
        let limpia = detectar_informado_rgb(&o, &o, &llave);
        assert!(limpia.acusados.is_empty());
        let otra = detectar_informado_rgb(&m, &o, &LlaveCliente::desde_bytes([4; 32]));
        assert!(otra.acusados.is_empty());
    }

    #[test]
    fn ciego_no_implementado() {
        let o = image::DynamicImage::ImageRgb8(imagen(2));
        let llave = LlaveCliente::desde_bytes([3; 32]);
        assert!(detectar(&o, None, Modo::Ciego, &llave).is_err());
        assert!(detectar(&o, None, Modo::Informado, &llave).is_err());
    }
}
