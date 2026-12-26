//! Ataques de video. Primero se decide qué cuadros quedan y en qué orden ([`Plan`]); después cada cuadro
//! se calcula por separado, sin tener el clip en memoria.
//!
//! Trabajan sobre el plano Y, que es el único que lleva marca. El JPEG comprime ese plano tal como está
//! en el clip: en rango limitado la huella vale 14 % menos que en una exportación a rango completo, así que
//! la prueba sale algo más dura.

use image::GrayImage;
use traze_core::rng::Rng;

use crate::{caja_de_recorte, filtro_al_azar, recomprimir_gris};

#[derive(Clone, Debug, PartialEq)]
pub enum AtaqueVideo {
    /// Quita cada cuadro con esta probabilidad.
    CuadrosPerdidos {
        fraccion: f32,
    },
    /// Quita cuadros seguidos en un punto al azar.
    Rafaga {
        cuadros: usize,
    },
    /// Velocidad de reproducción a los mismos cuadros por segundo: 1,25 acorta el clip. La semilla elige
    /// entre repetir o quitar cuadros y mezclar los vecinos.
    CambioRitmo {
        factor: f32,
    },
    /// Conversión de cuadros por segundo con la misma duración.
    Cadencia {
        de: f32,
        a: f32,
    },
    /// Deja un tramo de tantos cuadros en un punto al azar.
    Duracion {
        cuadros: usize,
    },
    /// Cambia el orden de las tomas.
    Escenas,
    JpegPorCuadro {
        calidad: u8,
    },
    /// El mismo recorte en todos los cuadros: fracción del área que se quita.
    Recorte {
        fraccion: f32,
    },
    /// La misma escala en todos los cuadros.
    Escala {
        factor: f32,
    },
    Cadena(Vec<AtaqueVideo>),
}

/// De dónde sale un cuadro de la copia: dos cuadros del clip marcado y el peso del segundo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Origen {
    pub a: usize,
    pub b: usize,
    pub peso: f32,
}

impl Origen {
    fn uno(a: usize) -> Self {
        Self { a, b: a, peso: 0.0 }
    }

    /// El cuadro que más pesa.
    pub fn principal(&self) -> usize {
        if self.peso > 0.5 {
            self.b
        } else {
            self.a
        }
    }
}

#[derive(Clone)]
enum Paso {
    Jpeg(u8),
    Recorte(f32, Rng),
    Escala(f32, Rng),
}

/// Un ataque ya sorteado para un clip concreto.
#[derive(Clone)]
pub struct Plan {
    pub cuadros: Vec<Origen>,
    pasos: Vec<Paso>,
}

impl Plan {
    /// `tomas` son los cuadros donde empieza cada toma del clip.
    pub fn nuevo(ataque: &AtaqueVideo, cuadros: usize, tomas: &[usize], rng: &mut Rng) -> Self {
        let mut p = Self {
            cuadros: (0..cuadros).map(Origen::uno).collect(),
            pasos: Vec::new(),
        };
        p.agregar(ataque, tomas, rng);
        p
    }

    fn agregar(&mut self, ataque: &AtaqueVideo, tomas: &[usize], rng: &mut Rng) {
        let n = self.cuadros.len();
        let azar = |rng: &mut Rng, tope: usize| (rng.siguiente() % (tope as u64 + 1)) as usize;
        match ataque {
            AtaqueVideo::CuadrosPerdidos { fraccion } => {
                let v = std::mem::take(&mut self.cuadros);
                let primero = v[0];
                self.cuadros = (v.into_iter())
                    .filter(|_| rng.uniforme() >= *fraccion as f64)
                    .collect();
                if self.cuadros.is_empty() {
                    self.cuadros.push(primero);
                }
            }
            AtaqueVideo::Rafaga { cuadros } => {
                let k = (*cuadros).min(n - 1);
                let a = azar(rng, n - k);
                self.cuadros.drain(a..a + k);
            }
            AtaqueVideo::Duracion { cuadros } => {
                let k = (*cuadros).clamp(1, n);
                let a = azar(rng, n - k);
                self.cuadros = self.cuadros[a..a + k].to_vec();
            }
            AtaqueVideo::CambioRitmo { factor } => self.remuestrear(*factor as f64, rng),
            AtaqueVideo::Cadencia { de, a } => self.remuestrear(*de as f64 / *a as f64, rng),
            AtaqueVideo::Escenas => {
                // Las tomas se reconocen por el cuadro de origen: sirve también tras otro ataque.
                let toma = |o: &Origen| tomas.partition_point(|t| *t <= o.a);
                let mut orden: Vec<usize> = (1..=tomas.len()).collect();
                let antes = orden.clone();
                while orden == antes && orden.len() > 1 {
                    for i in (1..orden.len()).rev() {
                        orden.swap(i, azar(rng, i));
                    }
                }
                let v = std::mem::take(&mut self.cuadros);
                for k in orden {
                    self.cuadros.extend(v.iter().filter(|o| toma(o) == k));
                }
            }
            AtaqueVideo::JpegPorCuadro { calidad } => self.pasos.push(Paso::Jpeg(*calidad)),
            AtaqueVideo::Recorte { fraccion } => {
                self.pasos.push(Paso::Recorte(*fraccion, rng.clone()));
                rng.siguiente();
            }
            AtaqueVideo::Escala { factor } => {
                self.pasos.push(Paso::Escala(*factor, rng.clone()));
                rng.siguiente();
            }
            AtaqueVideo::Cadena(v) => v.iter().for_each(|a| self.agregar(a, tomas, rng)),
        }
    }

    /// Avanza `paso` cuadros de la entrada por cada cuadro de la salida.
    fn remuestrear(&mut self, paso: f64, rng: &mut Rng) {
        let v = std::mem::take(&mut self.cuadros);
        // Mezclar un cuadro que ya era mezcla daría tres orígenes: en ese caso se toma el más cercano.
        let mezclar = rng.siguiente().is_multiple_of(2) && v.iter().all(|o| o.peso == 0.0);
        let n = (v.len() as f64 / paso).round().max(1.0) as usize;
        self.cuadros = (0..n)
            .map(|k| {
                let x = (k as f64 * paso).min((v.len() - 1) as f64);
                let i = x as usize;
                let j = (i + 1).min(v.len() - 1);
                let f = (x - i as f64) as f32;
                if mezclar {
                    Origen {
                        a: v[i].a,
                        b: v[j].a,
                        peso: f,
                    }
                } else if f > 0.5 {
                    v[j]
                } else {
                    v[i]
                }
            })
            .collect();
    }

    /// Calcula el cuadro `k` de la copia. `dar` entrega un cuadro del clip marcado.
    pub fn cuadro(&self, k: usize, dar: impl Fn(usize) -> GrayImage) -> GrayImage {
        let o = self.cuadros[k];
        let mut img = dar(o.a);
        if o.peso > 0.0 && o.b != o.a {
            for (a, b) in img.iter_mut().zip(dar(o.b).iter()) {
                let (x, y) = (*a as f32, *b as f32);
                *a = (x + o.peso * (y - x)).round() as u8;
            }
        }
        for p in &self.pasos {
            img = match p {
                Paso::Jpeg(q) => recomprimir_gris(&img, *q),
                Paso::Recorte(f, r) => {
                    let (w, h) = img.dimensions();
                    let (x, y, nw, nh) = caja_de_recorte(w, h, *f, &mut r.clone(), false);
                    image::imageops::crop_imm(&img, x, y, nw, nh).to_image()
                }
                Paso::Escala(f, r) => {
                    let lado = |v: u32| ((v as f32 * f).round() as u32).max(1);
                    let (w, h) = (lado(img.width()), lado(img.height()));
                    image::imageops::resize(&img, w, h, filtro_al_azar(&mut r.clone()))
                }
            };
        }
        img
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const TOMAS: [usize; 4] = [0, 70, 160, 220];

    fn plan(a: AtaqueVideo, s: u64) -> Vec<Origen> {
        Plan::nuevo(&a, 300, &TOMAS, &mut Rng::con_semilla(s)).cuadros
    }

    #[test]
    fn numero_de_cuadros_esperado() {
        for s in 0..50 {
            let n = |a| plan(a, s).len() as i64;
            assert_eq!(n(AtaqueVideo::Rafaga { cuadros: 30 }), 270);
            assert_eq!(n(AtaqueVideo::Duracion { cuadros: 90 }), 90);
            assert_eq!(n(AtaqueVideo::Escenas), 300);
            assert_eq!(n(AtaqueVideo::Cadencia { de: 30.0, a: 24.0 }), 240);
            assert!((n(AtaqueVideo::CambioRitmo { factor: 0.8 }) - 375).abs() <= 1);
            assert!((n(AtaqueVideo::CambioRitmo { factor: 1.25 }) - 240).abs() <= 1);
            // Binomial de media 210 y desviación 7,9.
            let p = n(AtaqueVideo::CuadrosPerdidos { fraccion: 0.3 });
            assert!((p - 210).abs() < 40, "{p}");
        }
    }

    #[test]
    fn orden_y_huecos() {
        for s in 0..50 {
            let v = plan(AtaqueVideo::Rafaga { cuadros: 30 }, s);
            let saltos = v.windows(2).filter(|w| w[1].a != w[0].a + 1).count();
            assert!(saltos <= 1);
            let v = plan(AtaqueVideo::Escenas, s);
            assert!(v.windows(2).any(|w| w[1].a < w[0].a));
            let mut a: Vec<usize> = v.iter().map(|o| o.a).collect();
            a.sort_unstable();
            assert_eq!(a, (0..300).collect::<Vec<_>>());
        }
        assert!(plan(AtaqueVideo::CuadrosPerdidos { fraccion: 1.0 }, 1).len() == 1);
    }

    #[test]
    fn misma_geometria_en_todos_los_cuadros() {
        let a = AtaqueVideo::Cadena(vec![
            AtaqueVideo::Recorte { fraccion: 0.25 },
            AtaqueVideo::Escala { factor: 0.75 },
            AtaqueVideo::JpegPorCuadro { calidad: 75 },
        ]);
        let p = Plan::nuevo(&a, 10, &[0], &mut Rng::con_semilla(3));
        let dar = |_| GrayImage::from_fn(96, 64, |x, y| image::Luma([(2 * x + y) as u8]));
        let c = p.cuadro(0, dar);
        assert_eq!(c.dimensions(), (62, 41));
        assert!((1..10).all(|k| p.cuadro(k, dar) == c));
    }

    #[test]
    fn mezcla_de_vecinos() {
        let p = Plan {
            cuadros: vec![Origen {
                a: 0,
                b: 1,
                peso: 0.25,
            }],
            pasos: Vec::new(),
        };
        let c = p.cuadro(0, |i| {
            GrayImage::from_pixel(2, 2, image::Luma([100 * i as u8]))
        });
        assert!(c.iter().all(|v| *v == 25));
    }
}
