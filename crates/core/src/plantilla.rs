//! Plantilla de sincronización (DEC-006): picos en la magnitud de la DFT sembrados por la llave del
//! cliente, iguales en todos sus archivos.
//!
//! Se construye con los mismos coeficientes DCT de la huella para que sobreviva a lo mismo que ella
//! y no gaste presupuesto de PSNR aparte. En una tesela de 8x8 bloques (64x64 píxeles), uno de cada
//! grupo de 2x2 es piloto: lleva signos fijos en vez de carga. La tesela se repite en toda la
//! imagen, así que su DFT es una rejilla de picos en múltiplos de 1/64 de ciclo por píxel, con una
//! magnitud y una fase que dependen de la llave. La magnitud da escala y rotación sin saber la
//! posición; la fase da la posición módulo 64 píxeles.

use crate::{
    carga::{IdContenido, VersionAlgoritmo},
    dct,
    fft::{Complejo, Fft2d},
    llaves::{LlaveCliente, Proposito},
    mascara::{Orden, Perfil},
    rng::Rng,
};

/// Lado de la tesela, en bloques de 8x8.
pub(crate) const TESELA_BLOQUES: usize = 8;
/// Lado de la tesela, en píxeles.
pub(crate) const TESELA: usize = 8 * TESELA_BLOQUES;
/// Peso relativo de la `j`-ésima frecuencia activa de un bloque en el patrón esperado. Los bloques
/// planos solo activan la primera; los texturizados, hasta seis.
const PESOS: [f32; 6] = [1.0, 0.6, 0.45, 0.3, 0.2, 0.1];
const PESOS_V4: [f32; 6] = [1.0, 0.6, 0.45, 0.35, 0.25, 0.1];

pub struct Plantilla {
    perfil: &'static Perfil,
    pesos: [f32; 6],
    piloto: [bool; TESELA_BLOQUES * TESELA_BLOQUES],
    signos: Vec<f32>,
}

/// Un pico de la plantilla: frecuencia en ciclos por píxel del original y peso.
#[derive(Clone, Copy, Debug)]
pub struct Pico {
    pub u: f64,
    pub v: f64,
    pub(crate) peso: f32,
}

impl Plantilla {
    /// La derivación no incluye el contenido (va en ceros): el detector ciego tiene que encontrar la
    /// plantilla antes de saber de qué archivo se trata. Las versiones 2 y 3 comparten plantilla.
    pub fn de_llave(llave: &LlaveCliente, v: VersionAlgoritmo) -> Self {
        let v = v.max(VersionAlgoritmo::V2);
        let semilla = if v == VersionAlgoritmo::V3 {
            VersionAlgoritmo::V2
        } else {
            v
        };
        Self::nueva(
            llave.rng(semilla, &IdContenido([0; 32]), Proposito::Plantilla),
            v.perfil(),
        )
    }

    pub(crate) fn nueva(mut rng: Rng, perfil: &'static Perfil) -> Self {
        const N: usize = TESELA_BLOQUES;
        let mut piloto = [false; N * N];
        for gy in 0..N / 2 {
            for gx in 0..N / 2 {
                let r = (rng.siguiente() % 4) as usize;
                piloto[(2 * gy + r / 2) * N + 2 * gx + r % 2] = true;
            }
        }
        let signos = (0..N * N * dct::FRECUENCIAS_MEDIAS.len())
            .map(|_| rng.signo())
            .collect();
        Self {
            perfil,
            pesos: if perfil.orden == Orden::Diagonal {
                PESOS_V4
            } else {
                PESOS
            },
            piloto,
            signos,
        }
    }

    /// `t` es la posición del bloque dentro de la tesela, en orden de fila.
    pub(crate) fn es_piloto(&self, t: usize) -> bool {
        self.piloto[t]
    }

    pub(crate) fn signo(&self, t: usize, f: usize) -> f32 {
        self.signos[t * dct::FRECUENCIAS_MEDIAS.len() + f]
    }

    /// Una tesela en píxeles, con el reparto de amplitudes de un bloque típico.
    pub(crate) fn patron(&self) -> Vec<f32> {
        let mut p = vec![0f32; TESELA * TESELA];
        for t in (0..self.piloto.len()).filter(|t| self.piloto[*t]) {
            let (bx, by) = (t % TESELA_BLOQUES, t / TESELA_BLOQUES);
            for (j, w) in self.pesos.iter().enumerate() {
                let f = self.perfil.frecuencia(t, j + 1, j);
                let b = dct::base(dct::FRECUENCIAS_MEDIAS[f]);
                let w = w * self.signo(t, f);
                for (k, v) in b.iter().enumerate() {
                    p[(by * 8 + k / 8) * TESELA + bx * 8 + k % 8] += w * v;
                }
            }
        }
        p
    }

    /// Los picos más fuertes de media circunferencia (la otra media es simétrica), con pesos de
    /// suma de cuadrados 1.
    pub fn picos(&self, cuantos: usize) -> Vec<Pico> {
        const N: usize = TESELA;
        let mut z: Vec<Complejo> = self
            .patron()
            .iter()
            .map(|v| Complejo::nuevo(*v, 0.0))
            .collect();
        Fft2d::nueva(N, N).aplicar(&mut z, false);
        let mut v: Vec<Pico> = Vec::new();
        let con_signo = |i: usize| i as f64 - if i > N / 2 { N as f64 } else { 0.0 };
        for y in 0..N {
            for x in 0..=N / 2 {
                let (u, w) = (con_signo(x) / N as f64, con_signo(y) / N as f64);
                let r = (u * u + w * w).sqrt();
                if (x == 0 && w <= 0.0) || !(0.03..=0.3).contains(&r) {
                    continue;
                }
                let c = z[y * N + x];
                v.push(Pico {
                    u,
                    v: w,
                    peso: c.re * c.re + c.im * c.im,
                });
            }
        }
        v.sort_by(|a, b| b.peso.total_cmp(&a.peso));
        v.truncate(cuantos);
        let n = v.iter().map(|p| p.peso * p.peso).sum::<f32>().sqrt();
        v.iter_mut().for_each(|p| p.peso /= n);
        v
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::mascara::PERFIL_V2;

    fn de(s: u64) -> Plantilla {
        Plantilla::nueva(Rng::con_semilla(s), &PERFIL_V2)
    }

    #[test]
    fn un_piloto_por_grupo_de_cuatro() {
        for s in 0..50 {
            let p = de(s);
            for g in 0..16 {
                let (gx, gy) = (g % 4, g / 4);
                let n = (0..4)
                    .filter(|r| p.es_piloto((2 * gy + r / 2) * 8 + 2 * gx + r % 2))
                    .count();
                assert_eq!(n, 1);
            }
        }
    }

    #[test]
    fn dos_llaves_dan_picos_distintos_y_el_contenido_no_cuenta() {
        let k = |b| LlaveCliente::desde_bytes([b; 32]);
        let (a, b) = (
            Plantilla::de_llave(&k(1), VersionAlgoritmo::V4),
            Plantilla::de_llave(&k(2), VersionAlgoritmo::V4),
        );
        assert_eq!(
            a.patron(),
            Plantilla::de_llave(&k(1), VersionAlgoritmo::V4).patron()
        );
        let (pa, pb) = (a.patron(), b.patron());
        let punto = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(a, b)| a * b).sum::<f32>();
        let c = punto(&pa, &pb) / (punto(&pa, &pa) * punto(&pb, &pb)).sqrt();
        assert!(c.abs() < 0.4, "{c}");
    }

    #[test]
    fn picos_en_la_corona_media_con_pesos_normalizados() {
        let v = de(3).picos(250);
        assert_eq!(v.len(), 250);
        assert!(v.iter().all(|p| {
            let r = (p.u * p.u + p.v * p.v).sqrt();
            (0.03..=0.3).contains(&r) && p.u >= 0.0
        }));
        assert!((v.iter().map(|p| p.peso * p.peso).sum::<f32>() - 1.0).abs() < 1e-4);
        assert!(v[0].peso > 3.0 * v[249].peso);
    }
}
