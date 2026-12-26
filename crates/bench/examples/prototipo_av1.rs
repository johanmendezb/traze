//! Prototipo de H5: ¿qué deja AV1 de la huella, y a qué tasa?
//!
//! Por cuantizador mide la tasa, el PSNR del códec, el puntaje del comprador con la geometría verdadera sobre el
//! cuadro entero y la detección a ciegas. Solo semillas de calibración. Uso: `-- [clips] [cuadros]`.

use traze_attacks::av1::recomprimir;
use traze_core::{
    acusar::Codigo,
    ciego,
    espectro::Ensanchado,
    proyectiva::Proyectiva,
    rng::Rng,
    video::{ciego as video, y4m::a_luma, Clip, Marcador},
    IdContenido, LlaveCliente, PlanoY, Resultado, VersionAlgoritmo,
};
use traze_synth::Video;

struct Listo(Vec<PlanoY>);

impl Clip for Listo {
    fn cuadros(&self) -> usize {
        self.0.len()
    }
    fn luma(&mut self, i: usize) -> Resultado<PlanoY> {
        Ok(self.0[i].clone())
    }
}

/// Kilobits por segundo, PSNR, puntaje con todos los cuadros y con uno de cada tres, y si se detecta.
fn probar(i: usize, q: u8, n: usize) -> [f64; 5] {
    let mut r = Rng::con_semilla(0xCA11_B000_0700_0000 + i as u64);
    let v = Video::nuevo(480, 270, n, 1, &mut r);
    let cab = v.cabecera();
    let mut b = [0u8; 32];
    b.iter_mut().for_each(|v| *v = r.siguiente() as u8);
    let k = LlaveCliente::desde_bytes(b);
    let c = IdContenido::de_bytes(&r.siguiente().to_le_bytes());
    let id = (r.siguiente() % 1000) as u16;
    let m = Marcador::nuevo(id, &k, &c);
    let y = cab.ancho * cab.alto;
    let marcados: Vec<_> = (0..n)
        .map(|j| {
            let mut c = v.cuadro(j);
            m.marcar_y(&mut c.datos[..y], cab.ancho, cab.alto, cab.rango)
                .expect("el plano es el del cuadro");
            c
        })
        .collect();
    let a = recomprimir(cab, &marcados, q);
    let ecm = (marcados.iter().zip(&a.cuadros))
        .flat_map(|(a, b)| a.datos[..y].iter().zip(&b.datos[..y]))
        .map(|(a, b)| (*a as f64 - *b as f64).powi(2))
        .sum::<f64>()
        / (n * y) as f64;
    let lumas: Vec<PlanoY> = (a.cuadros.iter())
        .map(|c| a_luma(&c.datos[..y], cab.ancho, cab.alto, cab.rango))
        .collect();
    let version = VersionAlgoritmo::ACTUAL;
    let puntaje = |paso: usize| {
        let b: Vec<_> = lumas.iter().step_by(paso).map(ciego::blanquear).collect();
        let s = ciego::acumular_pila(&b, &Proyectiva::IDENTIDAD, version.perfil()).unwrap();
        let z = s.suaves(&Ensanchado::de_llave(version, &k, &c), 0, 0);
        Codigo::de_llave(&k, &c)
            .puntajes(&z)
            .map_or(0.0, |p| p[id as usize])
    };
    let (todos, tercio) = (puntaje(1), puntaje(3));
    let d = video::detectar(&mut Listo(lumas), &[c], &[k]).unwrap();
    let si = (d.acusados.first()).is_some_and(|a| a.token.0 == id.to_string());
    let bits = a.paquetes.iter().map(Vec::len).sum::<usize>() as f64 * 8.0;
    [
        bits * 30.0 / n as f64 / 1000.0,
        10.0 * (65025.0 / ecm).log10(),
        todos,
        tercio,
        si as u8 as f64,
    ]
}

fn main() {
    let v: Vec<usize> = (std::env::args().skip(1))
        .filter_map(|a| a.parse().ok())
        .collect();
    let (n, cuadros) = (
        v.first().copied().unwrap_or(30),
        v.get(1).copied().unwrap_or(90),
    );
    println!("| Cuantizador | kb/s, mediana | PSNR, mediana | Puntaje con la geometría verdadera, todos los cuadros: mínimo, p10, mediana | Uno de cada tres, mediana | Sobre el umbral | Detecta |\n|---|---|---|---|---|---|---|");
    let u = video::umbral(1, 1);
    for q in [100, 120, 140, 160, 180, 200] {
        let hilos = 15;
        let r: Vec<[f64; 5]> = std::thread::scope(|s| {
            let m: Vec<_> = (0..hilos)
                .map(|h| {
                    s.spawn(move || {
                        (h..n)
                            .step_by(hilos)
                            .map(|i| probar(i, q, cuadros))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            m.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        let c = |k: usize| {
            let mut v: Vec<f64> = r.iter().map(|x| x[k]).collect();
            v.sort_by(f64::total_cmp);
            v
        };
        let (kb, ps, t, d) = (c(0), c(1), c(2), c(3));
        println!(
            "| {q} | {:.0} | {:.1} | {:.1}, {:.1}, {:.1} | {:.1} | {} de {n} | {} de {n} |",
            kb[n / 2],
            ps[n / 2],
            t[0],
            t[n / 10],
            t[n / 2],
            d[n / 2],
            t.iter().filter(|x| **x >= u).count(),
            c(4).iter().sum::<f64>()
        );
    }
}
