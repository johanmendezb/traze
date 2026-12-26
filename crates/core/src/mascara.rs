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
//! huella menor que medio paso. Con una amplitud por coeficiente de al menos `amplitud_minima`, el
//! coeficiente marcado cae en el escalón vecino y la huella sobrevive. Por eso el número de
//! coeficientes activos es el mayor que deja cada uno con esa amplitud mínima, y los bloques planos
//! solo usan las tres frecuencias con menor paso de cuantización.

#[cfg(test)]
use crate::dct::Bloque;
use crate::dct::FRECUENCIAS_MEDIAS;

/// En qué orden activa sus frecuencias un bloque.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Orden {
    /// Versión 1: rota con el bloque y depende de cuántas se activan.
    Rotado,
    /// Versiones 2 y 3: anidado, empieza por (2,0), (1,1) y (1,2) según el bloque.
    Anidado,
    /// Versión 4: anidado, empieza siempre por (1,1).
    Diagonal,
}

/// Parámetros de la máscara de una versión del formato. Publicada la versión, no se tocan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Perfil {
    /// Amplitud mínima en píxeles (valor cuadrático medio) en un bloque plano.
    pub(crate) rms_min: f32,
    /// Amplitud máxima en píxeles en un bloque muy texturizado.
    pub(crate) rms_max: f32,
    /// Cuánto sube la amplitud por cada nivel de desviación típica del bloque.
    pub(crate) pendiente: f32,
    /// Amplitud mínima por coeficiente activo (unidades DCT ortonormal).
    pub(crate) amplitud_minima: f32,
    /// Error cuadrático medio máximo de la huella en Y.
    pub(crate) mse_maximo: f32,
    pub(crate) orden: Orden,
}

/// Versiones 2 y 3. El tope de error equivale a un PSNR de 41,5 dB.
pub const PERFIL_V2: Perfil = Perfil {
    rms_min: 0.95,
    rms_max: 2.4,
    pendiente: 0.06,
    amplitud_minima: 7.5,
    mse_maximo: 65025.0 / 14125.4,
    orden: Orden::Anidado,
};
pub(crate) const PERFIL_V1: Perfil = Perfil {
    orden: Orden::Rotado,
    ..PERFIL_V2
};
/// Versión 4: los bloques planos concentran todo en (1,1), la única frecuencia media que sigue en un
/// coeficiente de paso bajo cuando la copia se reduce a la mitad antes de pasar por JPEG.
///
/// Un bloque plano lleva algo más de amplitud que en las versiones anteriores y cada coeficiente también:
/// menos coeficientes, pero cada uno por encima de la zona muerta. El SSIM medio baja menos de 0,001.
pub(crate) const PERFIL_V4: Perfil = Perfil {
    rms_min: 1.08,
    amplitud_minima: 9.0,
    orden: Orden::Diagonal,
    ..PERFIL_V2
};

impl Perfil {
    /// Amplitud objetivo en píxeles para un bloque con esa varianza y esa media.
    pub(crate) fn rms_bloque(&self, varianza: f32, media: f32) -> f32 {
        let textura = self.rms_min + self.pendiente * varianza.max(0.0).sqrt();
        // Weber: en zonas muy oscuras el ojo distingue mejor; se baja hasta un 10 %.
        let brillo = 0.9 + 0.1 * (media / 128.0).clamp(0.0, 1.0);
        (textura * brillo).clamp(self.rms_min * 0.9, self.rms_max)
    }

    pub(crate) fn reparto(&self, varianza: f32, media: f32) -> Reparto {
        let e = 8.0 * self.rms_bloque(varianza, media); // raíz de la energía del bloque
        let n = ((e / self.amplitud_minima).powi(2).floor() as usize)
            .clamp(1, FRECUENCIAS_MEDIAS.len());
        Reparto {
            amplitud: e / (n as f32).sqrt(),
            activos: n,
        }
    }

    /// La `j`-ésima posición (en `FRECUENCIAS_MEDIAS`) que activa el bloque `t` cuando la máscara pide
    /// `n`. `t` es el bloque del mosaico en la versión 1 y el de la tesela en las demás.
    #[inline]
    pub(crate) fn frecuencia(&self, t: usize, n: usize, j: usize) -> usize {
        match self.orden {
            Orden::Rotado => frecuencia_v1(t, n, j),
            Orden::Anidado => frecuencia_v2(t, j),
            Orden::Diagonal => frecuencia_v4(t, j),
        }
    }

    /// Todas las frecuencias en el orden en que las activa el bloque `t`.
    pub(crate) fn frecuencias(&self, t: usize) -> impl Iterator<Item = usize> + '_ {
        let n = FRECUENCIAS_MEDIAS.len();
        (0..n).map(move |j| self.frecuencia(t, n, j))
    }
}

/// Cómo se reparte la huella en un bloque.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reparto {
    /// Amplitud por coeficiente activo (DCT ortonormal).
    pub amplitud: f32,
    /// Número de frecuencias medias activas (1 a 12).
    pub activos: usize,
}

/// Versión 1: la `j`-ésima posición (en `FRECUENCIAS_MEDIAS`) activa en el bloque `tb` del mosaico
/// con `n` activos. Rota con el bloque para que todas las posiciones de la carga reciban señal.
#[inline]
pub(crate) fn frecuencia_v1(tb: usize, n: usize, j: usize) -> usize {
    let m = if n <= 3 {
        3
    } else if n <= 6 {
        6
    } else {
        FRECUENCIAS_MEDIAS.len()
    };
    (tb % m + j % m) % m
}

/// Versión 2: la `j`-ésima frecuencia que se activa en el bloque `t` de la tesela. No depende de
/// cuántas se activan: las de `n` contienen a las de `n - 1`. Así el detector ciego, que estima `n`
/// desde la copia, pierde poco cuando falla por uno.
#[inline]
pub(crate) fn frecuencia_v2(t: usize, j: usize) -> usize {
    match j {
        0..=2 => (t + j) % 3,
        3..=5 => 3 + (t + j) % 3,
        _ => 6 + (t + j) % 6,
    }
}

/// Versión 4: primero (1,1); después (2,0) y (0,2), (1,2) y (2,1), (0,3), y al final las demás. Las dos de
/// cada pareja se turnan entre bloques vecinos.
#[inline]
pub(crate) fn frecuencia_v4(t: usize, j: usize) -> usize {
    let par = |a: usize, b: usize, k: usize| {
        if (t + t / 8 + k).is_multiple_of(2) {
            a
        } else {
            b
        }
    };
    match j {
        0 => 1,
        1 | 2 => par(0, 3, j),
        3 | 4 => par(2, 4, j),
        5 => 5,
        _ => 6 + (t + j) % 6,
    }
}

/// Posiciones activas en el bloque `tb` con `n` activos (versión 1).
pub fn activos(tb: usize, n: usize) -> impl Iterator<Item = usize> {
    (0..n.min(FRECUENCIAS_MEDIAS.len())).map(move |j| frecuencia_v1(tb, n, j))
}

/// Factor de ganancia por coeficiente para un bloque DCT en la posición `bloque_mosaico` del
/// mosaico. Es cero fuera de las frecuencias activas.
#[cfg(test)]
pub(crate) fn ganancias(coeficientes: &Bloque, bloque_mosaico: usize) -> Bloque {
    // Parseval: la energía AC del bloque es la suma de cuadrados de los coeficientes AC.
    let ac: f32 = coeficientes[1..].iter().map(|c| c * c).sum();
    let r = PERFIL_V1.reparto(ac / 64.0, coeficientes[0] / 8.0);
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
        let r = PERFIL_V2.reparto(0.0, 128.0);
        assert_eq!(r.activos, 1);
        assert!(r.amplitud >= PERFIL_V2.amplitud_minima);
        for tb in 0..20 {
            assert!(activos(tb, 1).all(|f| f < 3));
        }
    }

    #[test]
    fn amplitud_nunca_baja_del_minimo_salvo_un_activo() {
        for i in 0..200 {
            let r = PERFIL_V2.reparto(i as f32 * i as f32, 128.0);
            assert!(r.activos == 1 || r.amplitud >= PERFIL_V2.amplitud_minima - 1e-4);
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
        assert!(PERFIL_V2.rms_bloque(0.0, 0.0) >= PERFIL_V2.rms_min * 0.9 - 1e-6);
        assert!(PERFIL_V2.rms_bloque(1e6, 255.0) <= PERFIL_V2.rms_max + 1e-6);
        assert!(PERFIL_V2.rms_bloque(100.0, 10.0) < PERFIL_V2.rms_bloque(100.0, 200.0));
    }

    /// En cada bloque, cada orden usa las doce frecuencias una sola vez. Las seis primeras son las que
    /// el modo ciego acumula.
    #[test]
    fn ordenes_completos_y_anidados() {
        for p in [PERFIL_V2, PERFIL_V4] {
            for t in 0..64 {
                let v: Vec<usize> = p.frecuencias(t).collect();
                assert!(v[..6].iter().all(|f| *f < 6));
                let mut o = v.clone();
                o.sort_unstable();
                assert_eq!(o, (0..12).collect::<Vec<_>>());
            }
        }
        assert!((0..64).all(|t| PERFIL_V4.frecuencia(t, 1, 0) == 1));
    }
}
