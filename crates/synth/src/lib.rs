//! Medios sintéticos para pruebas y benchmark (DEC-003). Todo sale de una semilla: degradados,
//! ruido con espectro 1/f, figuras con bordes, texturas finas y zonas planas, para cubrir los
//! casos donde la máscara perceptual sube o baja la fuerza.

use traze_core::{mate, rng::Rng};

/// Tipos de escena sintética. Cada uno estresa una parte distinta del embebedor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Escena {
    Degradado,
    Ruido1f,
    Figuras,
    Textura,
    Plana,
    Mezcla,
}

impl Escena {
    pub const TODAS: [Escena; 6] = [
        Escena::Degradado,
        Escena::Ruido1f,
        Escena::Figuras,
        Escena::Textura,
        Escena::Plana,
        Escena::Mezcla,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            Escena::Degradado => "degradado",
            Escena::Ruido1f => "ruido 1/f",
            Escena::Figuras => "figuras",
            Escena::Textura => "textura",
            Escena::Plana => "plana",
            Escena::Mezcla => "mezcla",
        }
    }
}

/// Plano RGB en coma flotante mientras se compone la escena.
struct Lienzo {
    w: usize,
    h: usize,
    d: Vec<[f32; 3]>,
}

impl Lienzo {
    fn nuevo(w: usize, h: usize, c: [f32; 3]) -> Self {
        Self {
            w,
            h,
            d: vec![c; w * h],
        }
    }

    fn a_imagen(&self) -> image::RgbImage {
        let mut img = image::RgbImage::new(self.w as u32, self.h as u32);
        for (p, c) in img.pixels_mut().zip(&self.d) {
            for k in 0..3 {
                p[k] = c[k].round().clamp(0.0, 255.0) as u8;
            }
        }
        img
    }
}

fn color(rng: &mut Rng, lo: f32, hi: f32) -> [f32; 3] {
    let mut c = [0f32; 3];
    for v in c.iter_mut() {
        *v = lo + (hi - lo) * rng.uniforme() as f32;
    }
    c
}

fn gauss(rng: &mut Rng) -> f32 {
    mate::gauss(rng) as f32
}

/// Seno y coseno portables: con los de la biblioteca del sistema, la misma semilla daría imágenes
/// distintas en macOS y en Linux.
fn seno_coseno(x: f32) -> (f32, f32) {
    let (s, c) = mate::seno_coseno(x as f64);
    (s as f32, c as f32)
}

/// Ruido de valor por octavas con amplitud proporcional al tamaño de celda: aproxima un espectro
/// de amplitud 1/f. Devuelve un plano de media cercana a 0 y desviación cercana a 1.
fn ruido_1f(w: usize, h: usize, rng: &mut Rng, celda_max: usize) -> Vec<f32> {
    let mut out = vec![0f32; w * h];
    let mut celda = celda_max.max(2);
    let mut amp_total = 0f32;
    while celda >= 2 {
        let gw = w / celda + 2;
        let gh = h / celda + 2;
        let rejilla: Vec<f32> = (0..gw * gh)
            .map(|_| rng.uniforme() as f32 * 2.0 - 1.0)
            .collect();
        let amp = celda as f32;
        amp_total += amp * amp;
        for y in 0..h {
            let fy = y as f32 / celda as f32;
            let (iy, ty) = (fy as usize, fy.fract());
            let sy = ty * ty * (3.0 - 2.0 * ty);
            for x in 0..w {
                let fx = x as f32 / celda as f32;
                let (ix, tx) = (fx as usize, fx.fract());
                let sx = tx * tx * (3.0 - 2.0 * tx);
                let a = rejilla[iy * gw + ix];
                let b = rejilla[iy * gw + ix + 1];
                let c = rejilla[(iy + 1) * gw + ix];
                let d = rejilla[(iy + 1) * gw + ix + 1];
                let v = (a + (b - a) * sx) + ((c + (d - c) * sx) - (a + (b - a) * sx)) * sy;
                out[y * w + x] += amp * v;
            }
        }
        celda /= 2;
    }
    // La varianza de un valor uniforme en [-1, 1] interpolado ronda 0,2.
    let norma = (amp_total * 0.2).sqrt().max(1e-6);
    for v in out.iter_mut() {
        *v /= norma;
    }
    out
}

fn degradado(l: &mut Lienzo, rng: &mut Rng) {
    let a = color(rng, 20.0, 235.0);
    let b = color(rng, 20.0, 235.0);
    let ang = rng.uniforme() as f32 * std::f32::consts::TAU;
    let (s, c) = seno_coseno(ang);
    let diag = ((l.w * l.w + l.h * l.h) as f32).sqrt();
    for y in 0..l.h {
        for x in 0..l.w {
            let t = (((x as f32 - l.w as f32 / 2.0) * c + (y as f32 - l.h as f32 / 2.0) * s)
                / diag
                + 0.5)
                .clamp(0.0, 1.0);
            let p = &mut l.d[y * l.w + x];
            for k in 0..3 {
                p[k] = a[k] + (b[k] - a[k]) * t;
            }
        }
    }
}

fn sumar_ruido(l: &mut Lienzo, plano: &[f32], amp: [f32; 3]) {
    for (p, v) in l.d.iter_mut().zip(plano) {
        for k in 0..3 {
            p[k] += amp[k] * v;
        }
    }
}

fn figuras(l: &mut Lienzo, rng: &mut Rng) {
    let n = 6 + (rng.siguiente() % 14) as usize;
    for _ in 0..n {
        let c = color(rng, 0.0, 255.0);
        let cx = rng.uniforme() as f32 * l.w as f32;
        let cy = rng.uniforme() as f32 * l.h as f32;
        let r = (0.05 + 0.25 * rng.uniforme() as f32) * l.w.min(l.h) as f32;
        let circulo = rng.siguiente() % 2 == 0;
        let (rx, ry) = (r, r * (0.4 + rng.uniforme() as f32 * 1.2));
        for y in 0..l.h {
            for x in 0..l.w {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                let dentro = if circulo {
                    dx * dx + dy * dy <= r * r
                } else {
                    dx.abs() <= rx && dy.abs() <= ry
                };
                if dentro {
                    l.d[y * l.w + x] = c;
                }
            }
        }
    }
}

fn textura(l: &mut Lienzo, rng: &mut Rng) {
    let base = color(rng, 70.0, 180.0);
    let ondas: Vec<(f32, f32, f32, f32, f32)> = (0..4)
        .map(|_| {
            let ang = rng.uniforme() as f32 * std::f32::consts::PI;
            let periodo = 2.5 + rng.uniforme() as f32 * 9.0;
            let amp = 10.0 + rng.uniforme() as f32 * 25.0;
            let fase = rng.uniforme() as f32 * std::f32::consts::TAU;
            let (s, c) = seno_coseno(ang);
            (c, s, periodo, amp, fase)
        })
        .collect();
    for y in 0..l.h {
        for x in 0..l.w {
            let mut v = 0.0;
            for &(c, s, per, amp, fase) in &ondas {
                let t = x as f32 * c + y as f32 * s;
                v += amp * seno_coseno(t * std::f32::consts::TAU / per + fase).0;
            }
            let g = 8.0 * gauss(rng);
            let p = &mut l.d[y * l.w + x];
            for k in 0..3 {
                p[k] = base[k] + v + g;
            }
        }
    }
}

fn plana(l: &mut Lienzo, rng: &mut Rng) {
    let c = color(rng, 40.0, 215.0);
    for p in l.d.iter_mut() {
        *p = c;
    }
    // Una pared real tiene algo de variación lenta y grano de sensor.
    let lento = ruido_1f(l.w, l.h, rng, 128);
    sumar_ruido(l, &lento, [2.0; 3]);
    for p in l.d.iter_mut() {
        let g = 1.0 * gauss(rng);
        for v in p.iter_mut() {
            *v += g;
        }
    }
}

fn generar(escena: Escena, w: usize, h: usize, rng: &mut Rng) -> Lienzo {
    let mut l = Lienzo::nuevo(w, h, [128.0; 3]);
    match escena {
        Escena::Degradado => {
            degradado(&mut l, rng);
            for p in l.d.iter_mut() {
                let g = 0.8 * gauss(rng);
                for v in p.iter_mut() {
                    *v += g;
                }
            }
        }
        Escena::Ruido1f => {
            l = Lienzo::nuevo(w, h, color(rng, 90.0, 170.0));
            let n = ruido_1f(w, h, rng, 128);
            let amp = 25.0 + rng.uniforme() as f32 * 20.0;
            let tinte = color(rng, 0.7, 1.3);
            sumar_ruido(&mut l, &n, [amp * tinte[0], amp * tinte[1], amp * tinte[2]]);
        }
        Escena::Figuras => {
            l = Lienzo::nuevo(w, h, color(rng, 0.0, 255.0));
            figuras(&mut l, rng);
        }
        Escena::Textura => textura(&mut l, rng),
        Escena::Plana => plana(&mut l, rng),
        Escena::Mezcla => {
            // Cuatro zonas separadas por una frontera al azar: degradado, 1/f, textura y figuras.
            let partes = [
                generar(Escena::Degradado, w, h, rng),
                generar(Escena::Ruido1f, w, h, rng),
                generar(Escena::Textura, w, h, rng),
                generar(Escena::Figuras, w, h, rng),
            ];
            let cx = (0.3 + 0.4 * rng.uniforme() as f32) * w as f32;
            let cy = (0.3 + 0.4 * rng.uniforme() as f32) * h as f32;
            for y in 0..h {
                for x in 0..w {
                    let i = (x as f32 >= cx) as usize + 2 * (y as f32 >= cy) as usize;
                    l.d[y * w + x] = partes[i].d[y * w + x];
                }
            }
        }
    }
    l
}

pub fn imagen(escena: Escena, ancho: u32, alto: u32, rng: &mut Rng) -> image::RgbImage {
    generar(escena, ancho as usize, alto as usize, rng).a_imagen()
}

/// Secuencia de cuadros con movimiento sintético (paneo, objetos que se mueven, cortes).
pub fn video(_ancho: u32, _alto: u32, _cuadros: usize, _rng: &mut Rng) -> Vec<image::RgbImage> {
    unimplemented!("E7: generador de video sintético")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn desviacion(img: &image::RgbImage) -> f32 {
        let v: Vec<f32> = img.pixels().map(|p| p[1] as f32).collect();
        let m = v.iter().sum::<f32>() / v.len() as f32;
        (v.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / v.len() as f32).sqrt()
    }

    #[test]
    fn misma_semilla_misma_imagen() {
        for e in Escena::TODAS {
            let a = imagen(e, 64, 48, &mut Rng::con_semilla(1));
            let b = imagen(e, 64, 48, &mut Rng::con_semilla(1));
            assert_eq!(a, b, "{}", e.nombre());
            assert_eq!(a.dimensions(), (64, 48));
        }
    }

    #[test]
    fn escenas_distintas_en_variacion() {
        let mut r = Rng::con_semilla(2);
        let plana = desviacion(&imagen(Escena::Plana, 128, 128, &mut r));
        let tex = desviacion(&imagen(Escena::Textura, 128, 128, &mut r));
        assert!(plana < 6.0, "plana {plana}");
        assert!(tex > 15.0, "textura {tex}");
    }

    #[test]
    fn ruido_1f_normalizado() {
        let n = ruido_1f(128, 128, &mut Rng::con_semilla(3), 64);
        let m = n.iter().sum::<f32>() / n.len() as f32;
        let s = (n.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / n.len() as f32).sqrt();
        assert!(s > 0.3 && s < 3.0, "{s}");
    }
}
