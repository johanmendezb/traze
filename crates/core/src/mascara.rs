//! Máscara perceptual por bloque: cuánto puede subir la amplitud sin verse (textura y luminancia).
//!
//! Modelo: la amplitud de la huella en píxeles (valor cuadrático medio por bloque) crece con la
//! desviación típica del bloque (enmascaramiento por textura) y algo con su brillo (ley de Weber),
//! con un piso que mantiene viva la señal en zonas planas sin bajar el SSIM de 0,98 (en una zona
//! plana el SSIM vale C2 / (C2 + var), así que la varianza añadida debe quedar cerca de 1) y un
//! techo que protege el PSNR de las escenas muy texturizadas.

use crate::dct::{Bloque, FRECUENCIAS_MEDIAS};

/// Amplitud mínima en píxeles (valor cuadrático medio) en un bloque plano.
pub const RMS_MIN: f32 = 0.6;
/// Amplitud máxima en píxeles en un bloque muy texturizado.
pub const RMS_MAX: f32 = 2.4;
/// Cuánto sube la amplitud por cada nivel de desviación típica del bloque.
pub const PENDIENTE_TEXTURA: f32 = 0.06;

/// Amplitud objetivo en píxeles para un bloque con esa varianza y esa media.
pub fn rms_bloque(varianza: f32, media: f32) -> f32 {
    let textura = RMS_MIN + PENDIENTE_TEXTURA * varianza.max(0.0).sqrt();
    // Weber: en zonas muy oscuras el ojo distingue mejor; se baja hasta un 25 %.
    let brillo = 0.75 + 0.25 * (media / 128.0).clamp(0.0, 1.0);
    (textura * brillo).clamp(RMS_MIN * 0.75, RMS_MAX)
}

/// Amplitud por coeficiente DCT (ortonormal) que produce `rms_bloque` en píxeles al repartirse
/// en las frecuencias medias: `rms = a * sqrt(nf / 64)`.
pub fn amplitud_coeficiente(varianza: f32, media: f32) -> f32 {
    rms_bloque(varianza, media) / (FRECUENCIAS_MEDIAS.len() as f32 / 64.0).sqrt()
}

/// Factor de ganancia por coeficiente para un bloque DCT. Es cero fuera de las frecuencias medias.
pub fn ganancias(coeficientes: &Bloque) -> Bloque {
    // Parseval: la energía AC del bloque es la suma de cuadrados de los coeficientes AC.
    let ac: f32 = coeficientes[1..].iter().map(|c| c * c).sum();
    let varianza = ac / 64.0;
    let media = coeficientes[0] / 8.0;
    let a = amplitud_coeficiente(varianza, media);
    let mut g = [0f32; 64];
    for &k in FRECUENCIAS_MEDIAS {
        g[k] = a;
    }
    g
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::dct;

    #[test]
    fn mas_textura_mas_ganancia() {
        let plano = [128f32; 64];
        let mut textura = [0f32; 64];
        for (i, v) in textura.iter_mut().enumerate() {
            *v = if (i + i / 8) % 2 == 0 { 100.0 } else { 156.0 };
        }
        let gp = ganancias(&dct::directa(&plano));
        let gt = ganancias(&dct::directa(&textura));
        let k = FRECUENCIAS_MEDIAS[0];
        assert!(gt[k] > gp[k]);
        assert_eq!(gp[0], 0.0);
    }

    #[test]
    fn respeta_piso_y_techo() {
        assert!(rms_bloque(0.0, 0.0) >= RMS_MIN * 0.75 - 1e-6);
        assert!(rms_bloque(1e6, 255.0) <= RMS_MAX + 1e-6);
    }

    #[test]
    fn oscuro_baja_ganancia() {
        assert!(rms_bloque(100.0, 10.0) < rms_bloque(100.0, 200.0));
    }
}
