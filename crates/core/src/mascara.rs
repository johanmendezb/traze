//! Máscara perceptual por bloque: cuánto puede subir la amplitud sin verse (textura y luminancia),
//! y en cuántos coeficientes se reparte.
//!
//! Modelo: la amplitud de la huella en píxeles (valor cuadrático medio por bloque) crece con la
//! desviación típica del bloque (enmascaramiento por textura) y algo con su brillo (ley de Weber),
//! con un piso que mantiene viva la señal en zonas planas sin bajar el SSIM de 0,98 (en una zona
//! plana el SSIM vale C2 / (C2 + var), así que la varianza añadida debe quedar cerca de 1) y un
//! techo que protege el PSNR de las escenas muy texturizadas.
//!
//! Reparto: esa energía se concentra en pocos coeficientes cuando el bloque es plano. En un bloque
//! plano el coeficiente del original vale casi cero, y JPEG lo cuantiza a cero junto con cualquier
//! huella menor que medio paso. Con una amplitud por coeficiente de al menos `AMPLITUD_MINIMA`, el
//! coeficiente marcado cae en el escalón vecino y la huella sobrevive. Por eso el número de
//! coeficientes activos es el mayor que deja cada uno con esa amplitud mínima, y los bloques planos
//! solo usan las tres frecuencias con menor paso de cuantización.

use crate::dct::{Bloque, FRECUENCIAS_MEDIAS};

/// Amplitud mínima en píxeles (valor cuadrático medio) en un bloque plano.
pub const RMS_MIN: f32 = 0.95;
/// Amplitud máxima en píxeles en un bloque muy texturizado.
pub const RMS_MAX: f32 = 2.4;
/// Cuánto sube la amplitud por cada nivel de desviación típica del bloque.
pub const PENDIENTE_TEXTURA: f32 = 0.06;
/// Amplitud mínima por coeficiente activo (unidades DCT ortonormal).
pub const AMPLITUD_MINIMA: f32 = 7.5;

/// Amplitud objetivo en píxeles para un bloque con esa varianza y esa media.
pub fn rms_bloque(varianza: f32, media: f32) -> f32 {
    let textura = RMS_MIN + PENDIENTE_TEXTURA * varianza.max(0.0).sqrt();
    // Weber: en zonas muy oscuras el ojo distingue mejor; se baja hasta un 10 %.
    let brillo = 0.9 + 0.1 * (media / 128.0).clamp(0.0, 1.0);
    (textura * brillo).clamp(RMS_MIN * 0.9, RMS_MAX)
}

/// Cómo se reparte la huella en un bloque.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reparto {
    /// Amplitud por coeficiente activo (DCT ortonormal).
    pub amplitud: f32,
    /// Número de frecuencias medias activas (1 a 12).
    pub activos: usize,
}

pub fn reparto(varianza: f32, media: f32) -> Reparto {
    let e = 8.0 * rms_bloque(varianza, media); // raíz de la energía del bloque
    let n = ((e / AMPLITUD_MINIMA).powi(2).floor() as usize).clamp(1, FRECUENCIAS_MEDIAS.len());
    Reparto {
        amplitud: e / (n as f32).sqrt(),
        activos: n,
    }
}

/// Versión 1: la `j`-ésima posición (en `FRECUENCIAS_MEDIAS`) activa en el bloque `tb` del mosaico
/// con `n` activos. Rota con el bloque para que todas las posiciones de la carga reciban señal.
#[inline]
pub fn frecuencia_v1(tb: usize, n: usize, j: usize) -> usize {
    let m = if n <= 3 {
        3
    } else if n <= 6 {
        6
    } else {
        FRECUENCIAS_MEDIAS.len()
    };
    (tb + j) % m
}

/// Versión 2: la `j`-ésima frecuencia que se activa en el bloque `t` de la tesela. No depende de
/// cuántas se activan: las de `n` contienen a las de `n - 1`. Así el detector ciego, que estima `n`
/// desde la copia, pierde poco cuando falla por uno.
#[inline]
pub fn frecuencia_v2(t: usize, j: usize) -> usize {
    match j {
        0..=2 => (t + j) % 3,
        3..=5 => 3 + (t + j) % 3,
        _ => 6 + (t + j) % 6,
    }
}

/// Todas las frecuencias en el orden en que las activa el bloque `t` (versión 2).
pub fn orden_v2(t: usize) -> impl Iterator<Item = usize> {
    (0..FRECUENCIAS_MEDIAS.len()).map(move |j| frecuencia_v2(t, j))
}

/// Posiciones activas en el bloque `tb` con `n` activos (versión 1).
pub fn activos(tb: usize, n: usize) -> impl Iterator<Item = usize> {
    (0..n).map(move |j| frecuencia_v1(tb, n, j))
}

/// Factor de ganancia por coeficiente para un bloque DCT en la posición `bloque_mosaico` del
/// mosaico. Es cero fuera de las frecuencias activas.
pub fn ganancias(coeficientes: &Bloque, bloque_mosaico: usize) -> Bloque {
    // Parseval: la energía AC del bloque es la suma de cuadrados de los coeficientes AC.
    let ac: f32 = coeficientes[1..].iter().map(|c| c * c).sum();
    let r = reparto(ac / 64.0, coeficientes[0] / 8.0);
    let mut g = [0f32; 64];
    for f in activos(bloque_mosaico, r.activos) {
        g[FRECUENCIAS_MEDIAS[f]] = r.amplitud;
    }
    g
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::dct;

    #[test]
    fn mas_textura_mas_energia() {
        let plano = [128f32; 64];
        let mut textura = [0f32; 64];
        for (i, v) in textura.iter_mut().enumerate() {
            *v = if (i + i / 8) % 2 == 0 { 100.0 } else { 156.0 };
        }
        let energia = |g: &Bloque| g.iter().map(|v| v * v).sum::<f32>();
        let gp = ganancias(&dct::directa(&plano), 0);
        let gt = ganancias(&dct::directa(&textura), 0);
        assert!(energia(&gt) > energia(&gp));
        assert_eq!(gp[0], 0.0);
    }

    #[test]
    fn plano_concentra_en_frecuencias_de_paso_bajo() {
        let r = reparto(0.0, 128.0);
        assert_eq!(r.activos, 1);
        assert!(r.amplitud >= AMPLITUD_MINIMA);
        for tb in 0..20 {
            assert!(activos(tb, 1).all(|f| f < 3));
        }
    }

    #[test]
    fn amplitud_nunca_baja_del_minimo_salvo_un_activo() {
        for i in 0..200 {
            let r = reparto(i as f32 * i as f32, 128.0);
            assert!(r.activos == 1 || r.amplitud >= AMPLITUD_MINIMA - 1e-4);
        }
    }

    #[test]
    fn rotacion_cubre_todas_las_posiciones() {
        let mut vistos = [false; 12];
        for tb in 0..12 {
            for f in activos(tb, 7) {
                vistos[f] = true;
            }
        }
        assert!(vistos.iter().all(|v| *v));
    }

    #[test]
    fn respeta_piso_y_techo() {
        assert!(rms_bloque(0.0, 0.0) >= RMS_MIN * 0.9 - 1e-6);
        assert!(rms_bloque(1e6, 255.0) <= RMS_MAX + 1e-6);
        assert!(rms_bloque(100.0, 10.0) < rms_bloque(100.0, 200.0));
    }
}
