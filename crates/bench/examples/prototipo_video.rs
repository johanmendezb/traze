//! Prototipo de E8-T012 para H4: ¿la palabra se reparte en segmentos de cuadros o se repite entera en cada
//! uno? Solo usa semillas de calibración. La sincronía de segmentos se da por sabida, lo que favorece
//! a los repartos frente a la repetición, que no la necesita.
//!
//! `cargo run --release -p traze-bench --example prototipo_video -- [clips]`

use traze_attacks::jpeg;
use traze_core::{
    acusar::{Codigo, LONGITUD},
    afin::Afin,
    ciego,
    espectro::{self, Ensanchado},
    plantilla::Plantilla,
    rng::Rng,
    video::{marcar::pesos_y, y4m::Rango},
    IdContenido, LlaveCliente, PlanoY,
};
use traze_synth::Video;

const SEMILLA: u64 = 0xCA11_B000_0000_E812;
const W: usize = 320;
const H: usize = 192;
const N: usize = 300;

/// Cómo se reparte la palabra en el tiempo.
#[derive(Clone, Copy)]
struct Reparto {
    nombre: &'static str,
    /// Partes de la palabra; cada segmento lleva una.
    partes: usize,
    /// Tablas de ensanchado distintas que se van turnando con la palabra entera.
    tablas: usize,
    /// Cuadros por segmento.
    largo: usize,
}

const REPARTOS: [Reparto; 6] = [
    Reparto {
        nombre: "entera en cada cuadro",
        partes: 1,
        tablas: 1,
        largo: N,
    },
    Reparto {
        nombre: "2 partes de 15 cuadros",
        partes: 2,
        tablas: 1,
        largo: 15,
    },
    Reparto {
        nombre: "4 partes de 15 cuadros",
        partes: 4,
        tablas: 1,
        largo: 15,
    },
    Reparto {
        nombre: "4 partes de 30 cuadros",
        partes: 4,
        tablas: 1,
        largo: 30,
    },
    Reparto {
        nombre: "6 partes de 30 cuadros",
        partes: 6,
        tablas: 1,
        largo: 30,
    },
    Reparto {
        nombre: "entera, 4 tablas de 15 cuadros",
        partes: 1,
        tablas: 4,
        largo: 15,
    },
];

impl Reparto {
    fn segmento(&self, i: usize) -> usize {
        i / self.largo % (self.partes * self.tablas)
    }
}

fn a_u8(y: &PlanoY) -> image::RgbImage {
    image::RgbImage::from_fn(y.ancho as u32, y.alto as u32, |a, b| {
        let v = y.datos[b as usize * y.ancho + a as usize];
        image::Rgb([v.round().clamp(0.0, 255.0) as u8; 3])
    })
}

fn sumar(a: &mut [f32], b: &[f32], k: f32) {
    a.iter_mut().zip(b).for_each(|(a, b)| *a += k * b);
}

fn main() {
    let clips: usize = std::env::args()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(24);
    println!("{clips} clips de {W}x{H} y {N} cuadros. Puntaje del comprador, mediana y mínimo, en sigmas.\n");
    println!("| Reparto | 1 cuadro | 3 s, 16 cuadros | 3 s sin 30 %, JPEG 50, 4 cuadros | lo mismo, 16 cuadros | promedio de 5 cuadros, 16 cuadros | huella recuperable |");
    println!("|---|---|---|---|---|---|---|");
    for r in REPARTOS {
        let v: Vec<Vec<f64>> = std::thread::scope(|s| {
            let m: Vec<_> = (0..clips)
                .map(|k| s.spawn(move || clip(&r, k as u64)))
                .collect();
            m.into_iter().map(|m| m.join().unwrap()).collect()
        });
        print!("| {} |", r.nombre);
        for c in 0..v[0].len() {
            let mut x: Vec<f64> = v.iter().map(|f| f[c]).collect();
            x.sort_by(|a, b| a.total_cmp(b));
            print!(" {:.2} ({:.2}) |", x[x.len() / 2], x[0]);
        }
        println!();
    }
    parpadeo(clips);
}

fn clip(r: &Reparto, k: u64) -> Vec<f64> {
    let mut rng = Rng::con_semilla(SEMILLA + k);
    let v = Video::nuevo(W, H, N, 3, &mut rng);
    let mut b = [0u8; 32];
    b.iter_mut().for_each(|v| *v = rng.siguiente() as u8);
    let llave = LlaveCliente::desde_bytes(b);
    let contenido = IdContenido([k as u8; 32]);
    let codigo = Codigo::de_llave(&llave, &contenido);
    let id = (rng.siguiente() % 1000) as usize;
    let palabra: Vec<i8> = (0..LONGITUD).map(|i| codigo.valor(id, i) as i8).collect();
    let n_bits = LONGITUD / r.partes;
    let plantilla = Plantilla::de_llave(&llave, traze_core::VersionAlgoritmo::V3);
    let ens: Vec<Ensanchado> = (0..r.partes * r.tablas)
        .map(|_| Ensanchado::con_plantilla(Rng::con_semilla(rng.siguiente()), n_bits, &plantilla))
        .collect();
    let limpio = |i: usize| {
        let mut y = Vec::new();
        v.y(i, &mut y);
        PlanoY {
            ancho: W,
            alto: H,
            datos: y.iter().map(|v| *v as f32).collect(),
        }
    };
    let huella = |y: &PlanoY, i: usize| {
        let s = r.segmento(i);
        let p = s % r.partes;
        espectro::senal(y, &palabra[p * n_bits..][..n_bits], &ens[s], 1.0)
    };
    let marcado = |i: usize| {
        let mut y = limpio(i);
        let d = huella(&y, i);
        sumar(&mut y.datos, &d.datos, 1.0);
        y.datos
            .iter_mut()
            .for_each(|v| *v = v.round().clamp(0.0, 255.0));
        y
    };
    let puntaje = |cuadros: &[usize], dar: &dyn Fn(usize) -> PlanoY| {
        let mut z = vec![0f32; LONGITUD];
        for i in cuadros {
            let b = ciego::blanquear(&dar(*i));
            let s = r.segmento(*i);
            let p = s % r.partes;
            if let Some(a) =
                ciego::acumular(&b, &Afin::IDENTIDAD.into(), &traze_core::mascara::PERFIL_V2)
            {
                sumar(
                    &mut z[p * n_bits..][..n_bits],
                    &a.suaves(&ens[s], 0, 0),
                    1.0,
                );
            }
        }
        codigo.puntajes(&z).map_or(0.0, |p| p[id])
    };
    // Recorte de 3 s en un punto al azar, y de ahí cuadros repartidos.
    let a = (rng.siguiente() % (N as u64 - 90)) as usize;
    let tramo: Vec<usize> = (a..a + 90).collect();
    let quedan: Vec<usize> = tramo
        .iter()
        .copied()
        .filter(|_| rng.uniforme() > 0.3)
        .collect();
    let de = |v: &[usize], n: usize| -> Vec<usize> {
        (0..n).map(|k| v[(2 * k + 1) * v.len() / (2 * n)]).collect()
    };
    let con_jpeg = |i: usize| {
        let c = jpeg(&a_u8(&marcado(i)), 50);
        PlanoY {
            ancho: W,
            alto: H,
            datos: c.pixels().map(|p| p[0] as f32).collect(),
        }
    };
    let promedio = |i: usize| {
        let mut s = PlanoY::nuevo(W, H);
        for j in i.saturating_sub(2)..=(i + 2).min(N - 1) {
            sumar(&mut s.datos, &marcado(j).datos, 0.2);
        }
        s
    };
    // Cuánto de la huella asoma al promediar el detalle fino de los cuadros que comparten patrón: es
    // la correlación entre ese promedio y el patrón verdadero. No se resta de nada.
    let comunes: Vec<usize> = (0..N).filter(|i| r.segmento(*i) == 0).step_by(3).collect();
    let (mut est, mut verdad) = (vec![0f32; W * H], vec![0f32; W * H]);
    for i in &comunes {
        let m = marcado(*i);
        let o = limpio(*i);
        let b = ciego::blanquear(&m);
        sumar(&mut est, &b.plano.datos, 1.0);
        sumar(&mut verdad, &m.datos, 1.0);
        sumar(&mut verdad, &o.datos, -1.0);
    }
    let punto = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| (x * y) as f64).sum::<f64>();
    let rho = punto(&est, &verdad) / (punto(&est, &est) * punto(&verdad, &verdad)).sqrt();
    vec![
        puntaje(&de(&tramo, 1), &marcado),
        puntaje(&de(&tramo, 16), &marcado),
        puntaje(&de(&quedan, 4), &con_jpeg),
        puntaje(&de(&quedan, 16), &con_jpeg),
        puntaje(&de(&tramo, 16), &promedio),
        rho,
    ]
}

/// Cambio de amplitud y de patrón de cada bloque entre cuadros vecinos, sin contar los cortes.
fn parpadeo(clips: usize) {
    let (mut n, mut rel, mut grandes, mut patron) = (0f64, 0f64, 0f64, 0f64);
    for k in 0..clips {
        let v = Video::nuevo(W, H, N, 3, &mut Rng::con_semilla(SEMILLA + k as u64));
        let inicios = v.inicios();
        let p = |i: usize| {
            let mut y = Vec::new();
            v.y(i, &mut y);
            pesos_y(&mut y, W, H, Rango::Limitado)
        };
        for i in (1..N).step_by(10).filter(|i| !inicios.contains(i)) {
            for (a, b) in p(i - 1).iter().zip(&p(i)) {
                let e = |r: &traze_core::mascara::Reparto| r.amplitud * (r.activos as f32).sqrt();
                let d = ((e(b) - e(a)) / e(a)).abs() as f64;
                n += 1.0;
                rel += d;
                grandes += (d > 0.1) as u8 as f64;
                patron += (a.activos != b.activos) as u8 as f64;
            }
        }
    }
    println!(
        "\nParpadeo entre cuadros vecinos: la amplitud de un bloque cambia {:.2} % de media, {:.2} % de los bloques cambian más de 10 % y {:.2} % cambian de número de frecuencias.",
        100.0 * rel / n,
        100.0 * grandes / n,
        100.0 * patron / n
    );
}
