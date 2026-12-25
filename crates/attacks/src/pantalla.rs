//! Foto de una pantalla, simulada. Modela lo que le pasa a la imagen entre la pantalla y el archivo de la
//! cámara; no imita un aparato concreto. Los parámetros y de dónde salen están en
//! `docs/investigacion/2026-12-25-captura-de-pantalla.md`.
//!
//! En orden: la imagen se emite en luz lineal a través de la rejilla de subpíxeles, la cámara la proyecta con
//! perspectiva, el lente la desenfoca, el sensor agrega ruido y el revelado vuelve a gamma con otra curva.
//! No simula el mosaico de color del sensor, la distorsión del lente ni el parpadeo de la pantalla.

use traze_core::{proyectiva::Proyectiva, rng::Rng};

#[derive(Clone, Debug, PartialEq)]
pub struct Captura {
    /// Ángulo entre el eje de la cámara y la perpendicular a la pantalla. La dirección es al azar.
    pub inclinacion: f32,
    /// Con la rejilla de subpíxeles visible, que al muestrearse da moiré.
    pub moire: bool,
    /// Desviación del desenfoque, en píxeles de la foto.
    pub desenfoque: f32,
    /// Multiplica el ruido de una toma con buena luz.
    pub ruido: f32,
}

/// Píxeles de la foto por píxel de la pantalla, ya reducida para compartirla.
const ESCALA: (f64, f64) = (1.0, 1.8);
/// Distancia de la cámara en lados largos de la imagen.
const DISTANCIA: (f64, f64) = (1.0, 1.5);
/// Giro de la cámara sobre su eje, en grados.
const GIRO: f64 = 2.0;
/// Desviación del desenfoque de un lente enfocado, en píxeles de la foto. Solo atenúa la rejilla.
const LENTE: f32 = 0.25;
/// Varianza del ruido con luz lineal entre 0 y 1: parte proporcional a la señal y parte fija.
const DISPARO: f32 = 2e-4;
const LECTURA: f32 = 4e-6;

fn a_lineal(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn a_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// Homografía de una cámara estenopeica que mira el centro de una imagen de `w x h`, y el tamaño de la foto
/// recortada a la imagen con un margen de fondo.
fn camara(w: f64, h: f64, grados: f64, rng: &mut Rng) -> (Proyectiva, u32, u32) {
    let entre = |rng: &mut Rng, r: (f64, f64)| r.0 + (r.1 - r.0) * rng.uniforme();
    let s = entre(rng, ESCALA);
    let d = entre(rng, DISTANCIA) * w.max(h);
    let giro = (GIRO * (2.0 * rng.uniforme() - 1.0)).to_radians();
    let rumbo = std::f64::consts::TAU * rng.uniforme();
    let (st, ct) = grados.to_radians().sin_cos();
    let (sr, cr) = rumbo.sin_cos();
    let (sg, cg) = giro.sin_cos();
    // La pantalla gira `grados` alrededor de un eje de su plano con ese rumbo (fórmula de Rodrigues).
    let r = [
        ct + cr * cr * (1.0 - ct),
        cr * sr * (1.0 - ct),
        cr * sr * (1.0 - ct),
        ct + sr * sr * (1.0 - ct),
        -sr * st,
        cr * st,
    ];
    let (cx, cy) = ((w - 1.0) / 2.0, (h - 1.0) / 2.0);
    let punto = |x: f64, y: f64| {
        let (x, y) = (x - cx, y - cy);
        let (a, b) = (r[0] * x + r[1] * y, r[2] * x + r[3] * y);
        let z = 1.0 + (r[4] * x + r[5] * y) / d;
        let (a, b) = (s * a / z, s * b / z);
        (cg * a - sg * b, sg * a + cg * b)
    };
    let esquinas = [
        (-0.5, -0.5),
        (w - 0.5, -0.5),
        (-0.5, h - 0.5),
        (w - 0.5, h - 0.5),
    ];
    let q = esquinas.map(|(x, y)| punto(x, y));
    let f = |v: [f64; 4]| {
        (
            v.iter().copied().fold(f64::MAX, f64::min),
            v.iter().copied().fold(f64::MIN, f64::max),
        )
    };
    let ((xa, xb), (ya, yb)) = (f(q.map(|p| p.0)), f(q.map(|p| p.1)));
    let m = 0.02 * (xb - xa).max(yb - ya);
    let q = q.map(|(x, y)| (x - xa + m, y - ya + m));
    let g = Proyectiva::de_puntos(esquinas, q).expect("las esquinas de una foto no están en línea");
    let lado = |a: f64, b: f64| (b - a + 2.0 * m).round() as u32;
    (g, lado(xa, xb), lado(ya, yb))
}

/// Desenfoque gaussiano separable de un plano.
fn desenfocar(d: &mut [f32], w: usize, sigma: f32) {
    let r = (3.0 * sigma).ceil() as isize;
    let mut k: Vec<f32> = (-r..=r)
        .map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp())
        .collect();
    let n: f32 = k.iter().sum();
    k.iter_mut().for_each(|v| *v /= n);
    let h = d.len() / w;
    let mut t = vec![0f32; d.len()];
    for (s, f) in t.chunks_exact_mut(w).zip(d.chunks_exact(w)) {
        for (x, s) in s.iter_mut().enumerate() {
            for (i, k) in k.iter().enumerate() {
                let j = (x as isize + i as isize - r).clamp(0, w as isize - 1);
                *s += k * f[j as usize];
            }
        }
    }
    d.fill(0.0);
    for (y, s) in d.chunks_exact_mut(w).enumerate() {
        for (i, k) in k.iter().enumerate() {
            let j = (y as isize + i as isize - r).clamp(0, h as isize - 1) as usize;
            for (s, v) in s.iter_mut().zip(&t[j * w..][..w]) {
                *s += k * v;
            }
        }
    }
}

/// Fotografía la imagen en una pantalla. Devuelve la foto y la transformación de la imagen a ella.
pub fn capturar(
    img: &image::RgbImage,
    c: &Captura,
    rng: &mut Rng,
) -> (image::RgbImage, Proyectiva) {
    let (w, h) = img.dimensions();
    let (g, fw, fh) = camara(w as f64, h as f64, c.inclinacion as f64, rng);
    let i = g
        .inversa()
        .expect("la homografía de una cámara se puede invertir");
    let tabla: Vec<f32> = (0..256).map(|v| a_lineal(v as f32 / 255.0)).collect();
    let entre = |rng: &mut Rng, a: f32, b: f32| a + (b - a) * rng.uniforme() as f32;
    // La luz del cuarto que refleja la pantalla, la exposición y la curva de la cámara.
    let luz = entre(rng, 0.002, 0.01);
    let exposicion = entre(rng, 0.8, 1.1);
    let gamma = entre(rng, 0.85, 1.2);
    let (n, mut planos) = (
        (fw * fh) as usize,
        [0; 3].map(|_| vec![0f32; (fw * fh) as usize]),
    );
    let luz_de = |x: i64, y: i64, k: usize| {
        let (x, y) = (x.clamp(0, w as i64 - 1), y.clamp(0, h as i64 - 1));
        tabla[img.get_pixel(x as u32, y as u32)[k] as usize]
    };
    let tau = std::f32::consts::TAU;
    for y in 0..fh {
        for x in 0..fw {
            let (ox, oy) = i.aplicar(x as f64, y as f64);
            let q = (y * fw + x) as usize;
            let dentro = ox >= -0.5 && oy >= -0.5 && ox < w as f64 - 0.5 && oy < h as f64 - 0.5;
            if !dentro {
                planos.iter_mut().for_each(|p| p[q] = 0.01);
                continue;
            }
            let (ix, iy) = (ox.floor(), oy.floor());
            let (fx, fy) = ((ox - ix) as f32, (oy - iy) as f32);
            for (k, p) in planos.iter_mut().enumerate() {
                let (a, b) = (ix as i64, iy as i64);
                let s = luz_de(a, b, k) * (1.0 - fx) + luz_de(a + 1, b, k) * fx;
                let t = luz_de(a, b + 1, k) * (1.0 - fx) + luz_de(a + 1, b + 1, k) * fx;
                p[q] = s + (t - s) * fy;
            }
            if c.moire {
                // Franjas verticales de un tercio de píxel y filas que ocupan cuatro quintos. Del patrón periódico
                // queda el primer armónico: el área que integra cada píxel del sensor borra los demás.
                let l = i.afin_en(x as f64, y as f64).m;
                let sigma = (LENTE * LENTE + c.desenfoque * c.desenfoque) as f64;
                let paso = |a: f64, b: f64| {
                    let sinc = |v: f64| {
                        let v = std::f64::consts::PI * v;
                        if v.abs() < 1e-6 {
                            1.0
                        } else {
                            v.sin() / v
                        }
                    };
                    let f2 = a * a + b * b;
                    let lente = (-2.0 * std::f64::consts::PI.powi(2) * sigma * f2).exp();
                    (sinc(a) * sinc(b) * lente) as f32
                };
                let mx = 1.654 * paso(l[0], l[1]);
                let my = 0.468 * paso(l[2], l[3]);
                let fila = 1.0 + my * (tau * (oy.rem_euclid(1.0) as f32)).cos();
                for (k, p) in planos.iter_mut().enumerate() {
                    let u = ox.rem_euclid(1.0) as f32 - (k as f32 - 1.0) / 3.0;
                    p[q] *= fila * (1.0 + mx * (tau * u).cos());
                }
            }
        }
    }
    if c.desenfoque > 0.0 {
        for p in &mut planos {
            desenfocar(p, fw as usize, c.desenfoque);
        }
    }
    let mut foto = image::RgbImage::new(fw, fh);
    for q in 0..n {
        let px = &mut foto.as_mut()[3 * q..3 * q + 3];
        for (o, p) in px.iter_mut().zip(&planos) {
            let v = exposicion * (p[q] + luz);
            let ruido = c.ruido * (DISPARO * v + LECTURA);
            let v = (v + ruido.sqrt() * traze_core::mate::gauss(rng) as f32).clamp(0.0, 1.0);
            *o = (255.0 * a_srgb(v).powf(gamma)).round() as u8;
        }
    }
    (foto, g)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const LEVE: Captura = Captura {
        inclinacion: 5.0,
        moire: false,
        desenfoque: 0.0,
        ruido: 1.0,
    };

    /// Las esquinas de la imagen caen dentro de la foto y 15 grados deforman lo que la óptica dice.
    #[test]
    fn la_camara_encuadra_y_deforma() {
        for s in 0..200 {
            let mut r = Rng::con_semilla(s);
            let (g, w, h) = camara(1080.0, 1350.0, 15.0, &mut r);
            let e = [(0.0, 0.0), (1079.0, 0.0), (0.0, 1349.0), (1079.0, 1349.0)];
            for (x, y) in e.map(|(x, y)| g.aplicar(x, y)) {
                assert!(x > 0.0 && y > 0.0 && x < w as f64 && y < h as f64);
            }
            // Escala local en cada esquina: con la cámara a entre 1 y 1,5 lados largos y 15 grados, la
            // distancia cambia como mucho un 17 % y el área como el cubo.
            let v = e.map(|(x, y)| g.afin_en(x, y).escala());
            let (lo, hi) = v
                .iter()
                .fold((f64::MAX, 0f64), |m, v| (m.0.min(*v), m.1.max(*v)));
            assert!((1.1..2.0).contains(&(hi / lo)), "{}", hi / lo);
            let (plana, _, _) = camara(1080.0, 1350.0, 0.0, &mut r);
            assert!(plana.m[6].abs() + plana.m[7].abs() < 1e-9);
        }
    }

    /// La transformación que se informa es la que sufrieron los píxeles.
    #[test]
    fn la_verdad_coincide_con_la_foto() {
        let o = image::RgbImage::from_fn(200, 160, |x, y| {
            image::Rgb([if (x / 40 + y / 40) % 2 == 0 { 40 } else { 200 }; 3])
        });
        for s in 0..10 {
            let c = Captura {
                inclinacion: 15.0,
                ..LEVE
            };
            let (f, g) = capturar(&o, &c, &mut Rng::con_semilla(s));
            for (x, y) in [(20, 20), (60, 20), (100, 100), (180, 140), (140, 140)] {
                let (u, v) = g.aplicar(x as f64, y as f64);
                let claro = f.get_pixel(u.round() as u32, v.round() as u32)[1] > 120;
                assert_eq!(claro, o.get_pixel(x, y)[1] > 120, "{s}: {x} {y}");
            }
        }
    }

    /// Sobre gris liso, la rejilla agrega variación, y el desenfoque la quita.
    #[test]
    fn el_moire_aparece_y_se_desenfoca() {
        let o = image::RgbImage::from_pixel(300, 300, image::Rgb([128; 3]));
        // Con la escala al azar, algunas fotos caen en un nulo de la rejilla: cuenta el promedio.
        let desv = |c: &Captura| {
            let una = |s| {
                let (f, _) = capturar(&o, c, &mut Rng::con_semilla(s));
                let (w, h) = f.dimensions();
                let c = image::imageops::crop_imm(&f, w / 4, h / 4, w / 2, h / 2).to_image();
                let v: Vec<f32> = c.pixels().map(|p| p[1] as f32).collect();
                let m = v.iter().sum::<f32>() / v.len() as f32;
                v.iter().map(|x| (x - m).powi(2)).sum::<f32>() / v.len() as f32
            };
            ((0..12).map(una).sum::<f32>() / 12.0).sqrt()
        };
        let moire = Captura {
            moire: true,
            ..LEVE
        };
        let borrosa = Captura {
            desenfoque: 1.2,
            ..moire.clone()
        };
        let (a, b, c) = (desv(&LEVE), desv(&moire), desv(&borrosa));
        assert!(a < 2.5 && b > 3.0 * a && c < 0.5 * b, "{a} {b} {c}");
    }
}
