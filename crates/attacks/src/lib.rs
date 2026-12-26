//! Ataques del benchmark. Existen solo para medir; no se publica un pipeline para quitar marcas
//! (DEC-002). Cada ataque es determinista dada su semilla.

#[cfg(feature = "av1")]
pub mod av1;
pub mod codec;
mod mensajeria;
mod pantalla;
mod video;

pub use mensajeria::{difuminar_banda, jpeg_420, poner_banda, sin_metadatos, ALTO_DE_BANDA};
pub use pantalla::Captura;
pub use video::{AtaqueVideo, Origen, Plan};

use image::imageops::FilterType;
use traze_core::{afin::Afin, proyectiva::Proyectiva, rng::Rng};

/// Un ataque parametrizado. El nombre y los parámetros salen tal cual en la fila del benchmark.
#[derive(Clone, Debug, PartialEq)]
pub enum Ataque {
    Ninguno,
    /// Fracción del área que se quita (0,10 a 0,50), con posición elegida por la semilla.
    Recorte {
        fraccion: f32,
    },
    /// Factor de escala (0,5 a 2,0) con el remuestreo del crate `image`; la semilla elige el filtro.
    Escala {
        factor: f32,
    },
    /// Quita `fraccion` del área dejando una esquina del original al azar.
    RecorteEsquina {
        fraccion: f32,
    },
    /// Escala distinta por eje.
    EscalaAnisotropa {
        horizontal: f32,
        vertical: f32,
    },
    /// Volteo horizontal (espejo).
    Volteo,
    /// Rotación alrededor del centro, con el sentido al azar. Conserva las dimensiones y rellena por
    /// espejo lo que queda sin imagen.
    Rotacion {
        grados: f32,
    },
    /// Escala y rotación continuas: escala uniforme en logaritmo entre `min` y `max`, y ángulo
    /// uniforme entre `-grados` y `grados`. Comprueba que los valores redondos de las demás filas no
    /// favorecen a la búsqueda.
    GeometriaAlAzar {
        min: f32,
        max: f32,
        grados: f32,
    },
    /// Recompresión JPEG con el codificador del crate `image`.
    Jpeg {
        calidad: u8,
    },
    /// Perfil genérico de una app de mensajería: si el lado largo pasa de `lado`, reduce hasta ahí, y
    /// comprime en JPEG 4:2:0.
    Mensajeria {
        lado: u32,
        calidad: u8,
    },
    /// Quita la banda donde va la marca visible, recortándola o difuminándola.
    QuitarBanda {
        difuminar: bool,
    },
    /// Foto de la pantalla que muestra la copia.
    Captura(Captura),
    /// Varios ataques seguidos, en orden.
    Cadena(Vec<Ataque>),
}

impl Ataque {
    pub fn nombre(&self) -> String {
        format!("{self:?}")
    }
}

pub fn aplicar_imagen(img: &image::RgbImage, ataque: &Ataque, rng: &mut Rng) -> image::RgbImage {
    aplicar_con_verdad(img, ataque, rng).0
}

/// Aplica el ataque y devuelve también la transformación que sufrió, solo para que el benchmark mida
/// el error de estimación. El detector nunca la recibe.
pub fn aplicar_con_verdad(
    img: &image::RgbImage,
    ataque: &Ataque,
    rng: &mut Rng,
) -> (image::RgbImage, Proyectiva) {
    if let Ataque::Captura(c) = ataque {
        return pantalla::capturar(img, c, rng);
    }
    if let Ataque::Cadena(pasos) = ataque {
        return pasos
            .iter()
            .fold((img.clone(), Proyectiva::IDENTIDAD), |(i, t), a| {
                let (c, p) = aplicar_con_verdad(&i, a, rng);
                (c, p.tras(&t))
            });
    }
    let (c, a) = aplicar_afin(img, ataque, rng);
    (c, a.into())
}

/// Los ataques sin perspectiva.
fn aplicar_afin(img: &image::RgbImage, ataque: &Ataque, rng: &mut Rng) -> (image::RgbImage, Afin) {
    let (w, h) = (img.width() as f64, img.height() as f64);
    let corrida = |x0: u32, y0: u32| Afin {
        t: [-(x0 as f64), -(y0 as f64)],
        ..Afin::IDENTIDAD
    };
    let escalada = |c: &image::RgbImage| {
        let (sx, sy) = (c.width() as f64 / w, c.height() as f64 / h);
        Afin {
            m: [sx, 0.0, 0.0, sy],
            t: [0.5 * sx - 0.5, 0.5 * sy - 0.5],
        }
    };
    match ataque {
        Ataque::Ninguno => (img.clone(), Afin::IDENTIDAD),
        Ataque::Recorte { fraccion } => {
            let (c, x0, y0) = recortar_en(img, *fraccion, rng, false);
            (c, corrida(x0, y0))
        }
        Ataque::RecorteEsquina { fraccion } => {
            let (c, x0, y0) = recortar_en(img, *fraccion, rng, true);
            (c, corrida(x0, y0))
        }
        Ataque::Escala { factor } => {
            let c = escalar(img, *factor, rng);
            let a = escalada(&c);
            (c, a)
        }
        Ataque::EscalaAnisotropa {
            horizontal,
            vertical,
        } => {
            let c = escalar_ejes(img, *horizontal, *vertical, rng);
            let a = escalada(&c);
            (c, a)
        }
        Ataque::Volteo => (
            image::imageops::flip_horizontal(img),
            Afin {
                m: [-1.0, 0.0, 0.0, 1.0],
                t: [w - 1.0, 0.0],
            },
        ),
        Ataque::Rotacion { grados } => {
            let g = if rng.siguiente().is_multiple_of(2) {
                *grados
            } else {
                -*grados
            };
            rotar(img, g, rng)
        }
        Ataque::GeometriaAlAzar { min, max, grados } => {
            let g = *grados * (2.0 * rng.uniforme() as f32 - 1.0);
            let f = *min * (*max / *min).powf(rng.uniforme() as f32);
            let (c, giro) = rotar(img, g, rng);
            let c = escalar(&c, f, rng);
            let a = escalada(&c);
            (c, a.tras(&giro))
        }
        Ataque::Jpeg { calidad } => (jpeg(img, *calidad), Afin::IDENTIDAD),
        Ataque::Mensajeria { lado, calidad } => {
            let largo = img.width().max(img.height());
            let c = if largo > *lado {
                escalar(img, *lado as f32 / largo as f32, rng)
            } else {
                img.clone()
            };
            let a = escalada(&c);
            (jpeg_420(&c, *calidad), a)
        }
        Ataque::QuitarBanda { difuminar: true } => (difuminar_banda(img), Afin::IDENTIDAD),
        Ataque::QuitarBanda { difuminar: false } => {
            let alto = img.height() - mensajeria::banda(img.height());
            (
                image::imageops::crop_imm(img, 0, 0, img.width(), alto).to_image(),
                Afin::IDENTIDAD,
            )
        }
        Ataque::Captura(_) | Ataque::Cadena(_) => unreachable!("los resuelve aplicar_con_verdad"),
    }
}

/// Núcleos de la rotación. Ninguno es el del detector (Catmull-Rom), para no darle ventaja (R-11).
fn nucleo_rotacion(k: u64, x: f64) -> f64 {
    let x = x.abs();
    match k {
        // Bilineal.
        0 => (1.0 - x).max(0.0),
        // Mitchell-Netravali.
        1 if x < 1.0 => (7.0 * x * x * x - 12.0 * x * x + 16.0 / 3.0) / 6.0,
        1 if x < 2.0 => (-7.0 / 3.0 * x * x * x + 12.0 * x * x - 20.0 * x + 32.0 / 3.0) / 6.0,
        // Lanczos-3.
        2 if x < 1e-9 => 1.0,
        2 if x < 3.0 => {
            let p = std::f64::consts::PI * x;
            3.0 * p.sin() * (p / 3.0).sin() / (p * p)
        }
        _ => 0.0,
    }
}

/// Rota `grados` alrededor del centro con un filtro al azar (bilineal, Mitchell o Lanczos-3).
pub fn rotar(img: &image::RgbImage, grados: f32, rng: &mut Rng) -> (image::RgbImage, Afin) {
    let (w, h) = img.dimensions();
    let k = rng.siguiente() % 3;
    let r = [1i64, 2, 3][k as usize];
    let (cx, cy) = ((w as f64 - 1.0) / 2.0, (h as f64 - 1.0) / 2.0);
    let giro = Afin::de_partes(1.0, 1.0, grados as f64, false);
    let (gx, gy) = giro.aplicar(cx, cy);
    let a = Afin {
        t: [cx - gx, cy - gy],
        ..giro
    };
    let inversa = a.inversa().expect("una rotación siempre se puede invertir");
    let espejo = |v: i64, n: u32| {
        let n = n as i64;
        let v = v.rem_euclid(2 * n);
        (if v < n { v } else { 2 * n - 1 - v }) as u32
    };
    let salida = image::RgbImage::from_fn(w, h, |x, y| {
        let (ox, oy) = inversa.aplicar(x as f64, y as f64);
        let (ix, iy) = (ox.floor() as i64, oy.floor() as i64);
        let (mut s, mut total) = ([0f64; 3], 0f64);
        for j in iy - r + 1..=iy + r {
            let wy = nucleo_rotacion(k, oy - j as f64);
            for i in ix - r + 1..=ix + r {
                let p = wy * nucleo_rotacion(k, ox - i as f64);
                let c = img.get_pixel(espejo(i, w), espejo(j, h));
                for q in 0..3 {
                    s[q] += p * c[q] as f64;
                }
                total += p;
            }
        }
        image::Rgb(s.map(|v| (v / total).round().clamp(0.0, 255.0) as u8))
    });
    (salida, a)
}

/// Quita `fraccion` del área conservando la proporción (cada lado se queda con
/// `sqrt(1 - fraccion)`); la posición del rectángulo que queda la elige la semilla.
pub fn recortar(img: &image::RgbImage, fraccion: f32, rng: &mut Rng) -> image::RgbImage {
    recortar_en(img, fraccion, rng, false).0
}

fn recortar_en(
    img: &image::RgbImage,
    fraccion: f32,
    rng: &mut Rng,
    esquina: bool,
) -> (image::RgbImage, u32, u32) {
    let (w, h) = img.dimensions();
    let (x0, y0, nw, nh) = caja_de_recorte(w, h, fraccion, rng, esquina);
    let c = image::imageops::crop_imm(img, x0, y0, nw, nh).to_image();
    (c, x0, y0)
}

/// Esquina y lados del rectángulo que queda tras un recorte.
fn caja_de_recorte(
    w: u32,
    h: u32,
    fraccion: f32,
    rng: &mut Rng,
    esquina: bool,
) -> (u32, u32, u32, u32) {
    let lado = (1.0 - fraccion.clamp(0.0, 0.99)).sqrt();
    let nw = ((w as f32 * lado).round() as u32).clamp(1, w);
    let nh = ((h as f32 * lado).round() as u32).clamp(1, h);
    let mut sitio = |libre: u32| {
        if esquina {
            (rng.siguiente() % 2) as u32 * libre
        } else {
            (rng.siguiente() % (libre + 1) as u64) as u32
        }
    };
    let (x0, y0) = (sitio(w - nw), sitio(h - nh));
    (x0, y0, nw, nh)
}

/// Escala uniforme con el remuestreo del crate `image`, con filtro bilineal, bicúbico o Lanczos-3
/// al azar. A propósito no es el del detector: medir con el mismo remuestreo lo favorecería (R-11).
pub fn escalar(img: &image::RgbImage, factor: f32, rng: &mut Rng) -> image::RgbImage {
    escalar_ejes(img, factor, factor, rng)
}

fn escalar_ejes(img: &image::RgbImage, fx: f32, fy: f32, rng: &mut Rng) -> image::RgbImage {
    let (w, h) = img.dimensions();
    let nw = ((w as f32 * fx).round() as u32).max(1);
    let nh = ((h as f32 * fy).round() as u32).max(1);
    image::imageops::resize(img, nw, nh, filtro_al_azar(rng))
}

fn filtro_al_azar(rng: &mut Rng) -> FilterType {
    [
        FilterType::Triangle,
        FilterType::CatmullRom,
        FilterType::Lanczos3,
    ][(rng.siguiente() % 3) as usize]
}

/// JPEG de un solo plano.
fn recomprimir_gris(img: &image::GrayImage, calidad: u8) -> image::GrayImage {
    let mut buf = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, calidad.clamp(1, 100))
        .encode_image(img)
        .expect("codificar JPEG en memoria no falla");
    image::load_from_memory_with_format(&buf, image::ImageFormat::Jpeg)
        .expect("el JPEG recién escrito se puede leer")
        .to_luma8()
}

/// Codifica y decodifica en JPEG con el codificador del crate `image`.
pub fn jpeg(img: &image::RgbImage, calidad: u8) -> image::RgbImage {
    let mut buf = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, calidad.clamp(1, 100))
        .encode_image(img)
        .expect("codificar JPEG en memoria no falla");
    image::load_from_memory_with_format(&buf, image::ImageFormat::Jpeg)
        .expect("el JPEG recién escrito se puede leer")
        .to_rgb8()
}

/// Mezcla de varias copias del mismo archivo, cada una de un comprador (DEC-002: solo para medir cuánto
/// resiste el código; no intenta estimar ni restar la huella).
#[derive(Clone, Debug, PartialEq)]
pub enum Mezcla {
    /// Promedio por píxel con el mismo peso.
    Promedio,
    /// Promedio por píxel con un peso por copia. Los pesos suman 1.
    Ponderada(Vec<f32>),
    /// Cada píxel sale de una sola copia. La semilla elige entre rejilla de rectángulos y franjas, su
    /// tamaño y qué copia va en cada una, con partes iguales: es el reparto que menos evidencia deja
    /// de cada coludido.
    Regiones,
}

/// Mezcla copias de las mismas dimensiones.
pub fn mezclar(copias: &[image::RgbImage], mezcla: &Mezcla, rng: &mut Rng) -> image::RgbImage {
    let (w, h) = copias[0].dimensions();
    assert!(copias.iter().all(|c| c.dimensions() == (w, h)));
    let pesos = match mezcla {
        Mezcla::Promedio => vec![1.0 / copias.len() as f32; copias.len()],
        Mezcla::Ponderada(p) => {
            assert_eq!(p.len(), copias.len(), "un peso por copia");
            assert!(
                (p.iter().sum::<f32>() - 1.0).abs() < 1e-4,
                "los pesos suman 1"
            );
            p.clone()
        }
        Mezcla::Regiones => {
            let mapa = regiones(w, h, copias.len(), rng);
            return image::RgbImage::from_fn(w, h, |x, y| {
                *copias[mapa[(y * w + x) as usize] as usize].get_pixel(x, y)
            });
        }
    };
    let mut suma = vec![0f32; copias[0].as_raw().len()];
    for (c, p) in copias.iter().zip(&pesos) {
        for (s, v) in suma.iter_mut().zip(c.as_raw()) {
            *s += p * *v as f32;
        }
    }
    let datos = suma.iter().map(|v| v.round().clamp(0.0, 255.0) as u8);
    image::RgbImage::from_raw(w, h, datos.collect()).expect("mismas dimensiones")
}

/// De qué copia sale cada píxel.
fn regiones(w: u32, h: u32, copias: usize, rng: &mut Rng) -> Vec<u8> {
    let mut entre = |a: u32, b: u32| a + (rng.siguiente() % (b - a + 1) as u64) as u32;
    let franjas = copias as u32 * entre(1, 4);
    let (cw, ch) = match entre(0, 2) {
        0 => (w, h.div_ceil(franjas).max(1)),
        1 => (w.div_ceil(franjas).max(1), h),
        // Rectángulos de entre un treintaidosavo y un cuarto del lado.
        _ => (
            entre((w / 32).max(1), (w / 4).max(1)),
            entre((h / 32).max(1), (h / 4).max(1)),
        ),
    };
    let (nx, ny) = (w.div_ceil(cw), h.div_ceil(ch));
    let mut de: Vec<u8> = (0..nx * ny).map(|i| (i % copias as u32) as u8).collect();
    for i in (1..de.len()).rev() {
        de.swap(i, (rng.siguiente() % (i as u64 + 1)) as usize);
    }
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (y / ch * nx + x / cw) as usize))
        .map(|k| de[k])
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use traze_core::{propiedad, prueba::exigir};

    fn img() -> image::RgbImage {
        image::RgbImage::from_fn(100, 80, |x, y| {
            image::Rgb([x as u8, y as u8, (x ^ y) as u8])
        })
    }

    #[test]
    fn dimensiones_en_mil_casos() {
        propiedad!(
            "dimensiones de ataques",
            1000,
            |g| (
                (g.entero(16, 90) as u32, g.entero(16, 90) as u32),
                (g.real(0.0, 0.9), g.entero(0, 1 << 30))
            ),
            |&((w, h), (f, s)): &((u32, u32), (f64, u64))| {
                if w == 0 || h == 0 {
                    return Ok(());
                }
                let o = image::RgbImage::new(w, h);
                let mut r = Rng::con_semilla(s);
                let f = f as f32;
                let c = recortar(&o, f, &mut r);
                let l = (1.0 - f).sqrt();
                let red = |v: u32, k: f32| ((v as f32 * k).round() as u32).max(1);
                exigir(c.dimensions() == (red(w, l), red(h, l)), "recorte")?;
                let e = escalar(&o, 0.5 + f, &mut r);
                exigir(
                    e.dimensions() == (red(w, 0.5 + f), red(h, 0.5 + f)),
                    "escala",
                )
            }
        );
    }

    #[test]
    fn jpeg_pesa_menos_con_menos_calidad() {
        let o = image::RgbImage::from_fn(64, 64, |x, y| {
            image::Rgb([(x * y) as u8, (x * 4) as u8, y as u8])
        });
        let peso = |q| {
            let mut b = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, q)
                .encode_image(&o)
                .unwrap();
            b.len()
        };
        let v = [95, 85, 75, 50].map(peso);
        assert!(v.windows(2).all(|p| p[0] > p[1]), "{v:?}");
    }

    #[test]
    fn cadena_aplica_en_orden() {
        let a = Ataque::Cadena(vec![
            Ataque::Recorte { fraccion: 0.25 },
            Ataque::Escala { factor: 0.5 },
        ]);
        let c = aplicar_imagen(&img(), &a, &mut Rng::con_semilla(7));
        assert_eq!(c.dimensions(), (44, 35));
    }

    #[test]
    fn recorte_quita_el_area_pedida() {
        let mut r = Rng::con_semilla(1);
        for f in [0.1f32, 0.25, 0.5] {
            let c = aplicar_imagen(&img(), &Ataque::Recorte { fraccion: f }, &mut r);
            let area = (c.width() * c.height()) as f32 / 8000.0;
            assert!((area - (1.0 - f)).abs() < 0.03, "{area}");
        }
    }

    #[test]
    fn escala_cambia_tamano() {
        let mut r = Rng::con_semilla(2);
        let c = aplicar_imagen(&img(), &Ataque::Escala { factor: 0.5 }, &mut r);
        assert_eq!(c.dimensions(), (50, 40));
        let c = aplicar_imagen(&img(), &Ataque::Escala { factor: 1.5 }, &mut r);
        assert_eq!(c.dimensions(), (150, 120));
    }

    #[test]
    fn jpeg_degrada_poco_en_calidad_alta() {
        let mut r = Rng::con_semilla(3);
        let o = image::RgbImage::from_fn(64, 64, |x, y| {
            image::Rgb([(x * 4) as u8, (y * 4) as u8, 90])
        });
        let a = aplicar_imagen(&o, &Ataque::Jpeg { calidad: 95 }, &mut r);
        let b = aplicar_imagen(&o, &Ataque::Jpeg { calidad: 50 }, &mut r);
        let err = |x: &image::RgbImage| {
            x.as_raw()
                .iter()
                .zip(o.as_raw())
                .map(|(p, q)| (*p as f32 - *q as f32).abs())
                .sum::<f32>()
        };
        assert!(err(&a) < err(&b));
        assert_eq!(a.dimensions(), o.dimensions());
    }

    #[test]
    fn ninguno_es_identidad() {
        let mut r = Rng::con_semilla(4);
        assert_eq!(aplicar_imagen(&img(), &Ataque::Ninguno, &mut r), img());
    }

    fn escena(s: u64) -> image::RgbImage {
        let (a, b) = (9.0 + s as f64 % 5.0, 14.0 + s as f64 % 7.0);
        image::RgbImage::from_fn(160, 120, |x, y| {
            let v = 128.0 + 60.0 * (x as f64 / a).sin() * (y as f64 / b).cos();
            image::Rgb([v as u8, v as u8, 90])
        })
    }

    /// PSNR del canal rojo, sin contar un margen por lado.
    fn psnr(a: &image::RgbImage, b: &image::RgbImage, margen: u32) -> f64 {
        let (mut e, mut n) = (0f64, 0f64);
        for y in margen..a.height() - margen {
            for x in margen..a.width() - margen {
                let d = a.get_pixel(x, y)[0] as f64 - b.get_pixel(x, y)[0] as f64;
                e += d * d;
                n += 1.0;
            }
        }
        10.0 * (255.0 * 255.0 * n / e.max(1e-9)).log10()
    }

    #[test]
    fn rotar_y_volver_pasa_30_db() {
        for s in 0..9 {
            let o = escena(s);
            let mut r = Rng::con_semilla(s);
            let (c, _) = rotar(&o, 5.0, &mut r);
            assert_eq!(c.dimensions(), o.dimensions());
            let (v, _) = rotar(&c, -5.0, &mut r);
            let p = psnr(&o, &v, 16);
            assert!(p > 30.0, "{s}: {p}");
        }
    }

    /// La transformación que se informa es la que sufrieron los píxeles.
    #[test]
    fn la_verdad_coincide_con_los_pixeles() {
        let (rec, esq) = (
            Ataque::Recorte { fraccion: 0.25 },
            Ataque::RecorteEsquina { fraccion: 0.5 },
        );
        let aniso = Ataque::EscalaAnisotropa {
            horizontal: 1.0,
            vertical: 0.9,
        };
        let azar = Ataque::GeometriaAlAzar {
            min: 0.7,
            max: 1.6,
            grados: 5.0,
        };
        let rot = Ataque::Rotacion { grados: 5.0 };
        let casos = [
            rec.clone(),
            esq,
            aniso,
            azar,
            Ataque::Volteo,
            rot.clone(),
            Ataque::Cadena(vec![rot, rec]),
        ];
        for (i, a) in casos.iter().enumerate() {
            let o = escena(i as u64);
            let (c, t) = aplicar_con_verdad(&o, a, &mut Rng::con_semilla(50 + i as u64));
            let (mut e, mut n) = (0f64, 0f64);
            for y in 20..100 {
                for x in 20..140 {
                    let (cx, cy) = t.aplicar(x as f64, y as f64);
                    let (cx, cy) = (cx.round(), cy.round());
                    if cx < 0.0 || cy < 0.0 || cx >= c.width() as f64 || cy >= c.height() as f64 {
                        continue;
                    }
                    let v = c.get_pixel(cx as u32, cy as u32)[0] as f64;
                    e += (v - o.get_pixel(x, y)[0] as f64).abs();
                    n += 1.0;
                }
            }
            assert!(n > 1000.0 && e / n < 4.0, "{a:?}: {}", e / n);
        }
    }

    #[test]
    fn mezclar_copias_iguales_da_la_misma_imagen() {
        let o = escena(3);
        for m in [
            Mezcla::Promedio,
            Mezcla::Regiones,
            Mezcla::Ponderada(vec![0.6, 0.3, 0.1]),
        ] {
            let c = [o.clone(), o.clone(), o.clone()];
            assert_eq!(mezclar(&c, &m, &mut Rng::con_semilla(1)), o, "{m:?}");
        }
    }

    #[test]
    fn el_promedio_pesa_como_se_pide() {
        let c = [0u8, 100, 200].map(|v| image::RgbImage::from_pixel(9, 7, image::Rgb([v; 3])));
        let v = |m| mezclar(&c, &m, &mut Rng::con_semilla(1)).get_pixel(4, 4)[0];
        assert_eq!(v(Mezcla::Promedio), 100);
        assert_eq!(v(Mezcla::Ponderada(vec![0.6, 0.3, 0.1])), 50);
    }

    /// Cada píxel sale de una sola copia y las partes son parecidas.
    #[test]
    fn regiones_de_una_sola_copia_y_parejas() {
        propiedad!(
            "regiones",
            300,
            |g| (g.entero(2, 3) as usize, g.entero(0, 1 << 40)),
            |&(k, s): &(usize, u64)| {
                if !(2..=3).contains(&k) {
                    return Ok(());
                }
                let c: Vec<_> = (0..k)
                    .map(|i| image::RgbImage::from_pixel(256, 200, image::Rgb([i as u8; 3])))
                    .collect();
                let m = mezclar(&c, &Mezcla::Regiones, &mut Rng::con_semilla(s));
                for i in 0..k {
                    let n = m.pixels().filter(|p| p.0 == [i as u8; 3]).count() as f64;
                    let parte = n / (256.0 * 200.0) * k as f64;
                    exigir((0.5..1.6).contains(&parte), "partes muy desiguales")?;
                }
                exigir(m.pixels().all(|p| (p[0] as usize) < k), "píxel mezclado")
            }
        );
    }

    #[test]
    fn recorte_de_esquina_toca_dos_bordes() {
        let mut vistas = std::collections::HashSet::new();
        for s in 0..40 {
            let (c, t) = aplicar_con_verdad(
                &img(),
                &Ataque::RecorteEsquina { fraccion: 0.5 },
                &mut Rng::con_semilla(s),
            );
            let (x, y) = (-t.m[2] as u32, -t.m[5] as u32);
            assert!(x == 0 || x == 100 - c.width());
            assert!(y == 0 || y == 80 - c.height());
            vistas.insert((x, y));
        }
        assert_eq!(vistas.len(), 4);
    }
}
