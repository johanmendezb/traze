//! Video sintético: tomas con paneo o cámara fija, objetos que se mueven, grano por cuadro y cortes.
//!
//! Cada cuadro sale solo de su número y de la semilla, así que se genera en cualquier orden y sin
//! guardar los anteriores. En memoria quedan los fondos de las tomas, no los cuadros.

use std::sync::OnceLock;

use crate::{color, gauss, generar, Escena};
use traze_core::{
    rng::Rng,
    video::{
        y4m::{a_luma, Cabecera, Cuadro, Rango},
        Clip,
    },
    PlanoY, Resultado,
};

/// Fracción de cada lado que la cámara puede recorrer sobre el fondo.
const HOLGURA: f32 = 0.35;
/// Muestras de grano ya sorteadas; cada fila de cada cuadro empieza en un punto al azar.
const GRANO: usize = 1 << 16;

struct Objeto {
    circulo: bool,
    yuv: [u8; 3],
    centro: [f32; 2],
    radio: [f32; 2],
    /// Píxeles por cuadro.
    paso: [f32; 2],
}

/// Fondo en 4:2:0, mayor que el cuadro para que la cámara pueda moverse.
struct Fondo {
    ancho: usize,
    y: Vec<u8>,
    u: Vec<u8>,
    v: Vec<u8>,
}

struct Toma {
    inicio: usize,
    escena: Escena,
    semilla: u64,
    /// Desplazamiento de la cámara en píxeles por cuadro.
    paso: [f32; 2],
    esquina: [f32; 2],
    objetos: Vec<Objeto>,
    grano: f32,
    fondo: OnceLock<Fondo>,
}

pub struct Video {
    cabecera: Cabecera,
    cuadros: usize,
    tomas: Vec<Toma>,
    semilla: u64,
    grano: Vec<f32>,
}

/// Movimiento de ida y vuelta entre 0 y `tope`.
fn rebotar(x: f32, tope: f32) -> f32 {
    if tope <= 0.0 {
        return 0.0;
    }
    let p = x.rem_euclid(2.0 * tope);
    if p > tope {
        2.0 * tope - p
    } else {
        p
    }
}

/// BT.601 de rango limitado.
fn yuv(c: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(|v| v.clamp(0.0, 255.0));
    let y = 0.299 * r + 0.587 * g + 0.114 * b;
    [
        16.0 + y * 219.0 / 255.0,
        128.0 + (b - y) / 1.772 * 224.0 / 255.0,
        128.0 + (r - y) / 1.402 * 224.0 / 255.0,
    ]
}

impl Video {
    /// Clip de `cuadros` cuadros a 30 por segundo con `cortes` cambios de toma.
    pub fn nuevo(ancho: usize, alto: usize, cuadros: usize, cortes: usize, rng: &mut Rng) -> Self {
        let cabecera =
            Cabecera::nueva(ancho, alto, (30, 1), Rango::Limitado).expect("dimensiones válidas");
        let entre = |rng: &mut Rng, a: f32, b: f32| a + (b - a) * rng.uniforme() as f32;
        // Cada toma dura al menos la mitad de lo que le tocaría en un reparto parejo.
        let largo = cuadros / (cortes + 1);
        let mut inicios = vec![0];
        for k in 1..=cortes {
            let corrido = (largo as f32 * entre(rng, -0.25, 0.25)) as isize;
            inicios.push((k * largo).saturating_add_signed(corrido));
        }
        let lado = ancho.min(alto) as f32;
        let tomas = inicios
            .into_iter()
            .map(|inicio| {
                // Una de cada tres tomas tiene la cámara fija: cuadros casi iguales.
                let fija = rng.siguiente().is_multiple_of(3);
                let v = if fija { 0.0 } else { lado / 150.0 };
                let objetos = (0..1 + rng.siguiente() % 3)
                    .map(|_| Objeto {
                        circulo: rng.siguiente().is_multiple_of(2),
                        yuv: yuv(color(rng, 0.0, 255.0)).map(|v| v.round() as u8),
                        centro: [entre(rng, 0.0, ancho as f32), entre(rng, 0.0, alto as f32)],
                        radio: [entre(rng, 0.04, 0.15) * lado, entre(rng, 0.04, 0.15) * lado],
                        paso: [
                            entre(rng, -1.0, 1.0) * lado / 60.0,
                            entre(rng, -1.0, 1.0) * lado / 60.0,
                        ],
                    })
                    .collect();
                Toma {
                    inicio,
                    escena: Escena::TODAS[(rng.siguiente() % 6) as usize],
                    semilla: rng.siguiente(),
                    paso: [entre(rng, -v, v), entre(rng, -v, v)],
                    esquina: [
                        entre(rng, 0.0, HOLGURA * ancho as f32),
                        entre(rng, 0.0, HOLGURA * alto as f32),
                    ],
                    objetos,
                    grano: entre(rng, 0.5, 2.0),
                    fondo: OnceLock::new(),
                }
            })
            .collect();
        Self {
            cabecera,
            cuadros,
            tomas,
            semilla: rng.siguiente(),
            grano: (0..GRANO).map(|_| gauss(rng)).collect(),
        }
    }

    pub fn cabecera(&self) -> &Cabecera {
        &self.cabecera
    }

    pub fn cuadros(&self) -> usize {
        self.cuadros
    }

    /// Primer cuadro de cada toma.
    pub fn inicios(&self) -> Vec<usize> {
        self.tomas.iter().map(|t| t.inicio).collect()
    }

    /// Si la cámara no se mueve en la toma del cuadro `i`.
    pub fn camara_fija(&self, i: usize) -> bool {
        self.toma(i).paso == [0.0; 2]
    }

    fn toma(&self, i: usize) -> &Toma {
        let k = self.tomas.partition_point(|t| t.inicio <= i);
        &self.tomas[k - 1]
    }

    fn fondo<'a>(&self, t: &'a Toma) -> &'a Fondo {
        t.fondo.get_or_init(|| {
            // Lados pares: el color va a la mitad de resolución.
            let mayor = |n: usize| (n as f32 * (1.0 + HOLGURA)) as usize / 2 * 2 + 4;
            let (w, h) = (mayor(self.cabecera.ancho), mayor(self.cabecera.alto));
            let l = generar(t.escena, w, h, &mut Rng::con_semilla(t.semilla));
            let p: Vec<[f32; 3]> = l.d.iter().map(|c| yuv(*c)).collect();
            let color = |k: usize| {
                let mut o = Vec::with_capacity(w * h / 4);
                for y in (0..h).step_by(2) {
                    for x in (0..w).step_by(2) {
                        let i = y * w + x;
                        let s = p[i][k] + p[i + 1][k] + p[i + w][k] + p[i + w + 1][k];
                        o.push((s / 4.0).round() as u8);
                    }
                }
                o
            };
            Fondo {
                ancho: w,
                y: p.iter().map(|c| c[0].round() as u8).collect(),
                u: color(1),
                v: color(2),
            }
        })
    }

    /// Dibuja un plano a escala `1 / e` del cuadro.
    #[allow(clippy::too_many_arguments)]
    fn plano(
        &self,
        t: &Toma,
        dt: f32,
        fondo: &[u8],
        ancho_fondo: usize,
        e: usize,
        canal: usize,
        out: &mut [u8],
    ) {
        let (cw, ch) = (self.cabecera.ancho, self.cabecera.alto);
        let (w, h) = (cw.div_ceil(e), ch.div_ceil(e));
        let tope = [HOLGURA * cw as f32, HOLGURA * ch as f32];
        // Posición par: el color queda alineado con la luminancia.
        let p =
            [0, 1].map(|k| rebotar(t.esquina[k] + t.paso[k] * dt, tope[k]) as usize / 2 * 2 / e);
        for (y, fila) in out.chunks_exact_mut(w).enumerate().take(h) {
            fila.copy_from_slice(&fondo[(p[1] + y) * ancho_fondo + p[0]..][..w]);
        }
        let f = e as f32;
        for o in &t.objetos {
            let c = [
                rebotar(o.centro[0] + o.paso[0] * dt, cw as f32) / f,
                rebotar(o.centro[1] + o.paso[1] * dt, ch as f32) / f,
            ];
            let r = [o.radio[0] / f, o.radio[1] / f];
            let y0 = (c[1] - r[1]).ceil().max(0.0) as usize;
            let y1 = ((c[1] + r[1]).floor() + 1.0).clamp(0.0, h as f32) as usize;
            for y in y0..y1 {
                let dy = (y as f32 - c[1]) / r[1];
                let m = if o.circulo {
                    r[0] * (1.0 - dy * dy).max(0.0).sqrt()
                } else {
                    r[0]
                };
                let x0 = (c[0] - m).ceil().max(0.0) as usize;
                let x1 = ((c[0] + m).floor() + 1.0).clamp(0.0, w as f32) as usize;
                if x0 < x1 {
                    out[y * w + x0..y * w + x1].fill(o.yuv[canal]);
                }
            }
        }
    }

    /// Plano Y del cuadro `i`.
    pub fn y(&self, i: usize, out: &mut Vec<u8>) {
        assert!(i < self.cuadros);
        let t = self.toma(i);
        let f = self.fondo(t);
        out.resize(self.cabecera.ancho * self.cabecera.alto, 0);
        self.plano(t, (i - t.inicio) as f32, &f.y, f.ancho, 1, 0, out);
        let mut r = Rng::con_semilla(self.semilla ^ (i as u64).wrapping_mul(0x9E37_79B9));
        for fila in out.chunks_mut(256) {
            let a = (r.siguiente() % (GRANO - 256) as u64) as usize;
            for (v, g) in fila.iter_mut().zip(&self.grano[a..a + 256]) {
                *v = (*v as f32 + t.grano * g + 0.5).clamp(1.0, 254.0) as u8;
            }
        }
    }

    /// Cuadro `i` completo, listo para escribirse en Y4M.
    pub fn cuadro(&self, i: usize) -> Cuadro {
        let mut c = Cuadro::nuevo(&self.cabecera);
        let n = self.cabecera.ancho * self.cabecera.alto;
        let mut y = Vec::new();
        self.y(i, &mut y);
        c.datos[..n].copy_from_slice(&y);
        let t = self.toma(i);
        let f = self.fondo(t);
        let dt = (i - t.inicio) as f32;
        let (u, v) = c.datos[n..].split_at_mut((self.cabecera.bytes_por_cuadro() - n) / 2);
        self.plano(t, dt, &f.u, f.ancho / 2, 2, 1, u);
        self.plano(t, dt, &f.v, f.ancho / 2, 2, 2, v);
        c
    }
}

impl Clip for &Video {
    fn cuadros(&self) -> usize {
        self.cuadros
    }

    fn luma(&mut self, i: usize) -> Resultado<PlanoY> {
        let mut y = Vec::new();
        self.y(i, &mut y);
        let c = &self.cabecera;
        Ok(a_luma(&y, c.ancho, c.alto, c.rango))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reproducible_en_cualquier_orden() {
        let v = || Video::nuevo(161, 91, 60, 3, &mut Rng::con_semilla(4));
        let (a, b) = (v(), v());
        let x: Vec<Cuadro> = (0..60).map(|i| a.cuadro(i)).collect();
        for i in (0..60).rev() {
            assert_eq!(b.cuadro(i), x[i], "{i}");
        }
        assert_eq!(a.inicios().len(), 4);
        assert_ne!(x[0], x[1]);
    }

    /// Un clip de 10 s en 1080p da los mismos bytes las dos veces (E4-T012).
    #[test]
    fn diez_segundos_en_1080p_reproducibles() {
        let v = || Video::nuevo(1920, 1080, 300, 3, &mut Rng::con_semilla(6));
        let (a, b) = (v(), v());
        for i in (0..300).step_by(23) {
            assert!(a.cuadro(i) == b.cuadro(i), "{i}");
        }
    }

    /// Los cortes cambian la imagen mucho más que el paso de un cuadro al siguiente.
    #[test]
    fn se_mueve_poco_a_poco_y_corta_de_golpe() {
        let mut cortes = 0;
        for s in 0..8 {
            let v = Video::nuevo(160, 96, 80, 3, &mut Rng::con_semilla(s));
            let y = |i| {
                let mut o = Vec::new();
                v.y(i, &mut o);
                o
            };
            let dif = |i: usize| {
                let (a, b) = (y(i - 1), y(i));
                let s: u32 = a.iter().zip(&b).map(|(a, b)| a.abs_diff(*b) as u32).sum();
                s as f32 / a.len() as f32
            };
            let inicios = v.inicios();
            for w in inicios.windows(2) {
                assert!(w[1] - w[0] >= 10);
                cortes += (dif(w[1]) > 1.5 * dif(w[1] - 1)) as usize;
            }
        }
        assert!(cortes >= 20, "{cortes}");
    }
}
