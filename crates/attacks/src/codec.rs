//! Códec propio entre cuadros, solo como ataque (DEC-005): compensación de movimiento por bloques de 16x16 y
//! residuo DCT 8x8 cuantizado. No hay formato de archivo: la copia son los cuadros reconstruidos y los bits son una
//! estimación de lo que ocuparían.

use traze_core::{
    dct::{directa, inversa, Bloque},
    video::y4m::{Cabecera, Cuadro},
};

/// Desplazamiento máximo de un vector, en píxeles de luma.
const ALCANCE: i32 = 16;
/// Lado de un bloque de movimiento en luma. En crominancia 4:2:0 es la mitad.
const BLOQUE: usize = 16;

/// Tabla de cuantización de luminancia de JPEG, en orden de fila. Sirve para los tres planos.
#[rustfmt::skip]
const TABLA: [u32; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61,
    12, 12, 14, 19, 26, 58, 60, 55,
    14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62,
    18, 22, 37, 56, 68, 109, 103, 77,
    24, 35, 55, 64, 81, 104, 113, 92,
    49, 64, 78, 87, 103, 121, 120, 101,
    72, 92, 95, 98, 112, 100, 103, 99,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Calidad {
    Alta,
    Media,
    Baja,
}

impl Calidad {
    /// Pasos de cuantización: la tabla de JPEG multiplicada por un porcentaje.
    ///
    /// Los porcentajes se calibraron solo por el PSNR en Y contra la entrada, sobre video sintético de 480x270 con
    /// la semilla de calibración (12 clips de 300 cuadros): alta 40,0 dB, media 34,2 dB y baja 29,7 dB. Entre clips varía
    /// unos 4 dB a cada lado. No se
    /// eligieron mirando lo que detecta Traze.
    fn pasos(self) -> [f32; 64] {
        let escala = match self {
            Self::Alta => 60,
            Self::Media => 750,
            Self::Baja => 2500,
        };
        TABLA.map(|t| ((t * escala + 50) / 100).max(1) as f32)
    }
}

/// Clip reconstruido y lo que ocuparía.
pub struct Recomprimido {
    pub cuadros: Vec<Cuadro>,
    pub bits: u64,
}

/// Codifica el clip. El primer cuadro va completo y los demás se predicen del anterior ya reconstruido. Con
/// `intra_cada` mayor que cero, además va completo uno de cada tantos.
pub fn recomprimir(
    cab: &Cabecera,
    cuadros: &[Cuadro],
    calidad: Calidad,
    intra_cada: usize,
) -> Recomprimido {
    let pasos = calidad.pasos();
    let (w, h) = (cab.ancho, cab.alto);
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let planos = [(0, w, h), (w * h, cw, ch), (w * h + cw * ch, cw, ch)];
    let mut salida: Vec<Cuadro> = Vec::with_capacity(cuadros.len());
    let mut bits = 0;
    for (k, c) in cuadros.iter().enumerate() {
        let previo = match k {
            0 => None,
            _ if intra_cada > 0 && k % intra_cada == 0 => None,
            _ => salida.last(),
        };
        let vectores = previo.map(|p| {
            let actual = Plano::nuevo(&c.datos[..w * h], w, h);
            estimar(&actual, &Plano::nuevo(&p.datos[..w * h], w, h), &mut bits)
        });
        let mut rec = Cuadro::nuevo(cab);
        for (n, &(inicio, pw, ph)) in planos.iter().enumerate() {
            let actual = Plano::nuevo(&c.datos[inicio..inicio + pw * ph], pw, ph);
            let prediccion = match (previo, &vectores) {
                (Some(p), Some(v)) => {
                    let r = Plano::nuevo(&p.datos[inicio..inicio + pw * ph], pw, ph);
                    Some(predecir(&r, v, w.div_ceil(BLOQUE), n > 0))
                }
                _ => None,
            };
            let destino = &mut rec.datos[inicio..inicio + pw * ph];
            bits += codificar_plano(&actual, prediccion.as_deref(), &pasos, destino);
        }
        salida.push(rec);
    }
    Recomprimido {
        cuadros: salida,
        bits,
    }
}

/// Un plano de 8 bits. Fuera de sus bordes repite el último píxel.
struct Plano<'a> {
    d: &'a [u8],
    w: usize,
    h: usize,
}

impl<'a> Plano<'a> {
    fn nuevo(d: &'a [u8], w: usize, h: usize) -> Self {
        Self { d, w, h }
    }

    fn en(&self, x: isize, y: isize) -> u8 {
        let x = x.clamp(0, self.w as isize - 1) as usize;
        let y = y.clamp(0, self.h as isize - 1) as usize;
        self.d[y * self.w + x]
    }
}

type Vector = (i32, i32);

/// Suma de diferencias absolutas del bloque que empieza en `(x0, y0)`, solo dentro del cuadro.
fn diferencia(actual: &Plano, previo: &Plano, x0: usize, y0: usize, v: Vector) -> u32 {
    let mut s = 0;
    let (px, py) = (x0 as isize + v.0 as isize, y0 as isize + v.1 as isize);
    let cabe = |x: usize, y: usize, p: &Plano| x + BLOQUE <= p.w && y + BLOQUE <= p.h;
    // Casi todos los bloques quedan enteros dentro de los dos cuadros: fila a fila y sin recortar coordenadas, el
    // compilador suma varios píxeles a la vez.
    if px >= 0 && py >= 0 && cabe(x0, y0, actual) && cabe(px as usize, py as usize, previo) {
        for k in 0..BLOQUE {
            let a = &actual.d[(y0 + k) * actual.w + x0..][..BLOQUE];
            let p = &previo.d[(py as usize + k) * previo.w + px as usize..][..BLOQUE];
            s += a
                .iter()
                .zip(p)
                .map(|(a, p)| u32::from(a.abs_diff(*p)))
                .sum::<u32>();
        }
        return s;
    }
    for y in y0..(y0 + BLOQUE).min(actual.h) {
        for x in x0..(x0 + BLOQUE).min(actual.w) {
            let p = previo.en(x as isize + v.0 as isize, y as isize + v.1 as isize);
            s += u32::from(actual.d[y * actual.w + x].abs_diff(p));
        }
    }
    s
}

/// Búsqueda en rombo: el rombo grande avanza mientras mejore y el pequeño termina. Parte del mejor entre el vector
/// nulo, los de los bloques de la izquierda y de arriba y una rejilla de paso 4.
fn buscar(actual: &Plano, previo: &Plano, x0: usize, y0: usize, vecinos: [Vector; 2]) -> Vector {
    const GRANDE: [Vector; 8] = [
        (0, -2),
        (1, -1),
        (2, 0),
        (1, 1),
        (0, 2),
        (-1, 1),
        (-2, 0),
        (-1, -1),
    ];
    const PEQUENO: [Vector; 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
    let sad = |v: Vector| (diferencia(actual, previo, x0, y0, v), v);
    let probar = |v: Vector, mejor: &mut (u32, Vector)| {
        if v.0.abs() <= ALCANCE && v.1.abs() <= ALCANCE {
            let s = sad(v);
            // Solo una mejora estricta mueve el centro, así la búsqueda termina.
            if s.0 < mejor.0 {
                *mejor = s;
            }
        }
    };
    let rombo = |mut mejor: (u32, Vector)| {
        loop {
            let c = mejor.1;
            for d in GRANDE {
                probar((c.0 + d.0, c.1 + d.1), &mut mejor);
            }
            if mejor.1 == c {
                break;
            }
        }
        let c = mejor.1;
        for d in PEQUENO {
            probar((c.0 + d.0, c.1 + d.1), &mut mejor);
        }
        mejor
    };
    let mut cerca = sad((0, 0));
    for v in vecinos {
        probar(v, &mut cerca);
    }
    // El rombo solo se queda en mínimos cercanos: otro parte del mejor punto de una rejilla gruesa.
    let mut lejos = cerca;
    for dy in (-ALCANCE..=ALCANCE).step_by(4) {
        for dx in (-ALCANCE..=ALCANCE).step_by(4) {
            probar((dx, dy), &mut lejos);
        }
    }
    let (cerca, lejos) = (rombo(cerca), rombo(lejos));
    if lejos.0 < cerca.0 {
        lejos.1
    } else {
        cerca.1
    }
}

/// Un vector por bloque de luma, en orden de fila. Suma a `bits` lo que cuestan como diferencia con el de la
/// izquierda.
fn estimar(actual: &Plano, previo: &Plano, bits: &mut u64) -> Vec<Vector> {
    let mut v: Vec<Vector> = Vec::new();
    let columnas = actual.w.div_ceil(BLOQUE);
    for y0 in (0..actual.h).step_by(BLOQUE) {
        let mut vecino = (0, 0);
        for x0 in (0..actual.w).step_by(BLOQUE) {
            let arriba = v.len().checked_sub(columnas).map_or((0, 0), |i| v[i]);
            let m = buscar(actual, previo, x0, y0, [vecino, arriba]);
            for d in [m.0 - vecino.0, m.1 - vecino.1] {
                *bits += gamma(2 * d.unsigned_abs() + 1);
            }
            vecino = m;
            v.push(m);
        }
    }
    v
}

/// El plano anterior movido bloque a bloque. En crominancia los bloques y los vectores van a la mitad.
fn predecir(previo: &Plano, vectores: &[Vector], columnas: usize, croma: bool) -> Vec<u8> {
    let (lado, medio) = if croma { (BLOQUE / 2, 2) } else { (BLOQUE, 1) };
    let mut p = Vec::with_capacity(previo.w * previo.h);
    for y in 0..previo.h {
        for x in 0..previo.w {
            let v = vectores[y / lado * columnas + x / lado];
            let (dx, dy) = (v.0.div_euclid(medio), v.1.div_euclid(medio));
            p.push(previo.en(x as isize + dx as isize, y as isize + dy as isize));
        }
    }
    p
}

/// Bits de un entero positivo en código gamma de Elias.
fn gamma(n: u32) -> u64 {
    u64::from(2 * n.ilog2() + 1)
}

/// Índices de un bloque en zigzag: de las frecuencias bajas a las altas.
fn zigzag() -> [usize; 64] {
    let mut v: [usize; 64] = std::array::from_fn(|i| i);
    v.sort_by_key(|&i| {
        let (x, y) = (i % 8, i / 8);
        (x + y, if (x + y) % 2 == 0 { x } else { y })
    });
    v
}

/// Cuantiza el residuo de cada bloque de 8x8, escribe la reconstrucción y devuelve los bits estimados. Sin
/// predicción, el bloque se codifica completo respecto del gris medio.
fn codificar_plano(
    actual: &Plano,
    prediccion: Option<&[u8]>,
    pasos: &[f32; 64],
    destino: &mut [u8],
) -> u64 {
    let (w, h) = (actual.w, actual.h);
    let pred = prediccion.map(|p| Plano::nuevo(p, w, h));
    let base = |x: isize, y: isize| pred.as_ref().map_or(128.0, |p| f32::from(p.en(x, y)));
    // En el residuo entre cuadros, lo que no llega a dos tercios de paso se descarta.
    let redondeo = if prediccion.is_some() { 1.0 / 3.0 } else { 0.5 };
    let orden = zigzag();
    let mut bits = 0;
    for y0 in (0..h).step_by(8) {
        for x0 in (0..w).step_by(8) {
            let punto = |i: usize| ((x0 + i % 8) as isize, (y0 + i / 8) as isize);
            let residuo: Bloque = std::array::from_fn(|i| {
                let (x, y) = punto(i);
                f32::from(actual.en(x, y)) - base(x, y)
            });
            let mut co = directa(&residuo);
            let mut ceros = 0;
            for &k in &orden {
                let nivel = (co[k].abs() / pasos[k] + redondeo).floor();
                if nivel == 0.0 {
                    ceros += 1;
                } else {
                    bits += gamma(ceros + 1) + gamma(nivel as u32) + 1;
                    ceros = 0;
                }
                co[k] = nivel.copysign(co[k]) * pasos[k];
            }
            // Fin de bloque.
            bits += 1;
            let r = inversa(&co);
            for (i, r) in r.iter().enumerate() {
                let (x, y) = punto(i);
                if (x as usize) < w && (y as usize) < h {
                    let v = (base(x, y) + r).round().clamp(0.0, 255.0);
                    destino[y as usize * w + x as usize] = v as u8;
                }
            }
        }
    }
    bits
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use traze_core::rng::Rng;
    use traze_synth::Video;

    fn clip(w: usize, h: usize, n: usize) -> (Cabecera, Vec<Cuadro>) {
        let v = Video::nuevo(w, h, n, 1, &mut Rng::con_semilla(5));
        (v.cabecera().clone(), (0..n).map(|i| v.cuadro(i)).collect())
    }

    fn psnr(a: &[u8], b: &[u8]) -> f64 {
        let e = a.iter().zip(b);
        let e = e.map(|(a, b)| (f64::from(*a) - f64::from(*b)).powi(2));
        10.0 * (255.0f64.powi(2) / (e.sum::<f64>() / a.len() as f64)).log10()
    }

    #[test]
    fn mas_calidad_da_mas_psnr_y_mas_bits() {
        let (cab, v) = clip(160, 90, 12);
        let y = cab.ancho * cab.alto;
        let medir = |q| {
            let r = recomprimir(&cab, &v, q, 0);
            let p = v.iter().zip(&r.cuadros);
            let p = p.map(|(a, b)| psnr(&a.datos[..y], &b.datos[..y]));
            (p.sum::<f64>() / v.len() as f64, r.bits)
        };
        let (a, m, b) = (
            medir(Calidad::Alta),
            medir(Calidad::Media),
            medir(Calidad::Baja),
        );
        assert!(a.0 > m.0 && m.0 > b.0, "{a:?} {m:?} {b:?}");
        assert!(a.1 > m.1 && m.1 > b.1, "{a:?} {m:?} {b:?}");
    }

    /// Fija el rango de cada calidad en los cuatro primeros clips de calibración, del tamaño y largo del benchmark.
    /// Con clips cortos el PSNR sale más alto. Fuera de estos márgenes el ataque no dice nada (R-19).
    #[test]
    fn cada_calidad_queda_en_su_rango_de_psnr() {
        let medir = |i: u64| {
            let mut rng = Rng::con_semilla(0xCA11_B000_0000_0000 + i);
            let v = Video::nuevo(480, 270, 300, 3, &mut rng);
            let cab = v.cabecera().clone();
            let v: Vec<_> = (0..300).map(|i| v.cuadro(i)).collect();
            let y = cab.ancho * cab.alto;
            [Calidad::Alta, Calidad::Media, Calidad::Baja].map(|q| {
                let r = recomprimir(&cab, &v, q, 0);
                let p = v.iter().zip(&r.cuadros);
                let p = p.map(|(a, b)| psnr(&a.datos[..y], &b.datos[..y]));
                p.sum::<f64>() / v.len() as f64
            })
        };
        let clips: Vec<[f64; 3]> = std::thread::scope(|s| {
            let m: Vec<_> = (0..4).map(|i| s.spawn(move || medir(i))).collect();
            m.into_iter().map(|m| m.join().unwrap()).collect()
        });
        let rangos = [39.0..41.0, 33.0..35.0, 28.0..31.0];
        for (k, rango) in rangos.into_iter().enumerate() {
            let medio = clips.iter().map(|c| c[k]).sum::<f64>() / clips.len() as f64;
            println!("calidad {k}: {medio:.2} dB");
            assert!(rango.contains(&medio), "calidad {k}: {medio}");
        }
    }

    #[test]
    fn un_cuadro_estatico_casi_no_deja_residuo() {
        let (cab, v) = clip(160, 90, 1);
        let quieto = vec![v[0].clone(); 4];
        let uno = recomprimir(&cab, &quieto[..1], Calidad::Alta, 0);
        let cuatro = recomprimir(&cab, &quieto, Calidad::Alta, 0);
        assert!(
            (cuatro.bits - uno.bits) * 10 < uno.bits,
            "{} {}",
            uno.bits,
            cuatro.bits
        );
        // Con un cuadro completo de cada dos, el tercero vuelve a costar como el primero.
        let intra = recomprimir(&cab, &quieto, Calidad::Alta, 2);
        assert!(intra.bits > uno.bits * 2);
    }

    #[test]
    fn la_diferencia_por_filas_es_la_de_pixel_a_pixel() {
        let mut rng = Rng::con_semilla(9);
        let mut ruido = || -> Vec<u8> { (0..48 * 40).map(|_| rng.siguiente() as u8).collect() };
        let (a, b) = (ruido(), ruido());
        let (a, b) = (Plano::nuevo(&a, 48, 40), Plano::nuevo(&b, 48, 40));
        for (x0, y0) in [(0, 0), (16, 16), (32, 32)] {
            for v in [(0, 0), (-1, 3), (5, -7), (16, 16), (-16, -16)] {
                let mut lenta = 0;
                for y in y0..(y0 + BLOQUE).min(a.h) {
                    for x in x0..(x0 + BLOQUE).min(a.w) {
                        let p = b.en(x as isize + v.0 as isize, y as isize + v.1 as isize);
                        lenta += u32::from(a.d[y * a.w + x].abs_diff(p));
                    }
                }
                assert_eq!(diferencia(&a, &b, x0, y0, v), lenta, "{x0} {y0} {v:?}");
            }
        }
    }

    #[test]
    fn el_movimiento_sigue_un_paneo() {
        let escena = traze_synth::imagen(
            traze_synth::Escena::Mezcla,
            256,
            192,
            &mut Rng::con_semilla(3),
        );
        let ventana = |dx: u32, dy: u32| -> Vec<u8> {
            (0..96 * 144)
                .map(|i| escena.get_pixel(dx + i % 144, dy + i / 144)[1])
                .collect()
        };
        let a = ventana(20, 20);
        let previo = Plano::nuevo(&a, 144, 96);
        for (dx, dy) in [(3, 2), (7, 4), (12, 8)] {
            let b = ventana(20 + dx, 20 + dy);
            let actual = Plano::nuevo(&b, 144, 96);
            let p = predecir(&previo, &estimar(&actual, &previo, &mut 0), 9, false);
            let (con, sin) = (psnr(&b, &p), psnr(&b, &a));
            assert!(con > 25.0 && con > sin + 6.0, "{dx} {dy}: {con} {sin}");
        }
    }

    #[test]
    fn es_repetible_y_admite_tamanos_que_no_son_multiplo() {
        for (w, h) in [(34, 18), (162, 90), (17, 9), (2, 2)] {
            let (cab, v) = clip(160, 90, 3);
            // El generador pide lados grandes: los clips pequeños salen de recortar este.
            let chica = Cabecera::nueva(w, h, (30, 1), cab.rango).unwrap();
            let recortados: Vec<Cuadro> = (v.iter())
                .map(|c| {
                    let mut r = Cuadro::nuevo(&chica);
                    let n = r.datos.len();
                    r.datos
                        .iter_mut()
                        .enumerate()
                        .for_each(|(i, p)| *p = c.datos[i * c.datos.len() / n]);
                    r
                })
                .collect();
            let a = recomprimir(&chica, &recortados, Calidad::Alta, 0);
            let b = recomprimir(&chica, &recortados, Calidad::Alta, 0);
            assert_eq!(a.bits, b.bits);
            assert!(a.cuadros == b.cuadros && a.cuadros.len() == 3);
            for (o, r) in recortados.iter().zip(&a.cuadros) {
                assert_eq!(o.datos.len(), r.datos.len());
                let p = psnr(&o.datos, &r.datos);
                // Los clips recortados a saltos son casi ruido: solo se comprueba que la reconstrucción se parece.
                assert!(p > 25.0, "{w}x{h}: {p}");
            }
        }
    }
}
