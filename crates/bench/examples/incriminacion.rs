//! ¿Puede una coalición de hasta 3 compradores acusar a un inocente sin la llave? (E11-T002)
//!
//! Trabaja sobre las correlaciones que ve el detector, no sobre imágenes: a la coalición se le regala lo que en la
//! práctica tendría que estimar, sus propias palabras en claro y hasta las probabilidades secretas. Mide el puntaje
//! más alto entre todos los inocentes contra la cota. No produce ningún archivo. Uso: `-- [coaliciones]`.

use traze_core::{
    acusar::{Codigo, LONGITUD, PALABRAS},
    ecc, imagen,
    rng::Rng,
    IdContenido, LlaveCliente,
};

#[derive(Clone, Copy)]
enum Estrategia {
    Promedio,
    Minoria,
    SoloDiferencias,
    AlAzarDondeDifieren,
    UnosDondeDifieren,
    PocasPosiciones,
    ContraLasProbabilidades,
    InocenteElegidoAlAzar,
    ConLaPalabraRobada,
}

use Estrategia::*;

const TODAS: [(Estrategia, &str); 9] = [
    (Promedio, "Promedio"),
    (Minoria, "El valor menos común en cada posición"),
    (
        SoloDiferencias,
        "Solo la diferencia entre copias, amplificada",
    ),
    (AlAzarDondeDifieren, "Signo al azar donde difieren"),
    (UnosDondeDifieren, "Todo a uno donde difieren"),
    (PocasPosiciones, "Toda la energía en 30 posiciones"),
    (
        ContraLasProbabilidades,
        "Conoce las probabilidades y escribe siempre el valor raro",
    ),
    (
        InocenteElegidoAlAzar,
        "Inventa una palabra para el inocente",
    ),
    (ConLaPalabraRobada, "Control: tiene la copia del inocente"),
];

/// Correlaciones que logra la coalición. `objetivo` es el inocente al que quiere acusar.
fn salida(e: Estrategia, c: &Codigo, v: &[usize], objetivo: usize, r: &mut Rng) -> Vec<f32> {
    let pocas = (r.siguiente() % (LONGITUD as u64 - 30)) as usize;
    (0..LONGITUD)
        .map(|i| {
            let w = |j: usize| c.valor(j, i);
            let s: f32 = v.iter().map(|j| w(*j)).sum::<f32>() / v.len() as f32;
            let difieren = s.abs() < 0.99;
            let azar = r.signo();
            match e {
                Promedio => s,
                Minoria if difieren && s != 0.0 => -s.signum(),
                Minoria => s,
                SoloDiferencias => (w(v[0]) - w(v[v.len() - 1])) * 4.0,
                AlAzarDondeDifieren if difieren => 3.0 * azar,
                UnosDondeDifieren if difieren => 3.0,
                AlAzarDondeDifieren | UnosDondeDifieren => s,
                PocasPosiciones if (pocas..pocas + 30).contains(&i) => 20.0 * azar,
                PocasPosiciones => 0.0,
                // La fracción de unos entre todas las palabras delata la probabilidad.
                ContraLasProbabilidades => {
                    let unos: f32 = (0..64).map(w).sum();
                    -unos
                }
                InocenteElegidoAlAzar => azar,
                ConLaPalabraRobada => w(objetivo),
            }
        })
        .collect()
}

#[derive(Clone, Copy, Default)]
struct Cuenta {
    peor: f64,
    /// Puntajes desde 3, 4 y 5 σ.
    sobre: [usize; 3],
    acusados: usize,
    elegido: usize,
    total: usize,
}

fn main() {
    let n: usize = (std::env::args().nth(1).and_then(|a| a.parse().ok())).unwrap_or(2000);
    let t = imagen::umbral_ciego(1, 1);
    println!("{n} coaliciones por estrategia, de 1 a 3 compradores, cada una con llave y contenido propios. {} puntajes de inocentes por fila. Umbral ciego {t:.2} σ.\n", n * (PALABRAS - 3));
    println!("| Estrategia | Peor inocente, σ | Sobre 3 σ (cota {:.1e}) | Sobre 4 σ (cota {:.1e}) | Sobre 5 σ (cota {:.1e}) | Inocentes acusados | Acusado el elegido |\n|---|---|---|---|---|---|---|", (-4.5f64).exp(), (-8f64).exp(), (-12.5f64).exp());
    for (e, nombre) in TODAS {
        let hilos = 15;
        let r: Vec<Cuenta> = std::thread::scope(|s| {
            let m: Vec<_> = (0..hilos)
                .map(|h| {
                    s.spawn(move || {
                        let mut c3 = Cuenta::default();
                        for i in (h..n).step_by(hilos) {
                            let mut r = Rng::con_semilla(0x1E0C_0000_0000 + i as u64);
                            let mut b = [0u8; 32];
                            b.iter_mut().for_each(|v| *v = r.siguiente() as u8);
                            let k = LlaveCliente::desde_bytes(b);
                            let c = Codigo::de_llave(&k, &IdContenido::de_bytes(&b));
                            let mut v: Vec<usize> = Vec::new();
                            while v.len() < 1 + i % 3 {
                                let j = (r.siguiente() % PALABRAS as u64) as usize;
                                if !v.contains(&j) {
                                    v.push(j);
                                }
                            }
                            let objetivo = (0..PALABRAS).find(|j| !v.contains(j)).unwrap();
                            let z = salida(e, &c, &v, objetivo, &mut r);
                            let Some(p) = c.puntajes(&z) else { continue };
                            for (_, u) in p.iter().enumerate().filter(|(j, _)| !v.contains(j)) {
                                c3.peor = c3.peor.max(*u);
                                c3.total += 1;
                                for (s, x) in c3.sobre.iter_mut().zip([3.0, 4.0, 5.0]) {
                                    *s += (*u >= x) as usize;
                                }
                                c3.acusados += (*u >= t) as usize;
                            }
                            // Los que se buscan después de dar con el primero.
                            let culpables: Vec<usize> =
                                v.iter().copied().filter(|j| p[*j] >= t).collect();
                            if !culpables.is_empty() {
                                let s = c.siguientes(&z, &culpables, imagen::GEOMETRIAS_CIEGAS);
                                c3.acusados += s.iter().filter(|x| !v.contains(&x.0)).count();
                            }
                            c3.elegido += (p[objetivo] >= t) as usize;
                        }
                        c3
                    })
                })
                .collect();
            m.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let s = |f: fn(&Cuenta) -> usize| r.iter().map(f).sum::<usize>();
        let total = s(|x| x.total) as f64;
        println!(
            "| {nombre} | {:.2} | {:.1e} | {:.1e} | {:.1e} | {} | {} |",
            r.iter().map(|x| x.peor).fold(0.0, f64::max),
            s(|x| x.sobre[0]) as f64 / total,
            s(|x| x.sobre[1]) as f64 / total,
            s(|x| x.sobre[2]) as f64 / total,
            s(|x| x.acusados),
            s(|x| x.elegido)
        );
    }
    println!("\n{}", formatos_viejos(n));
}

/// Los formatos 1 y 2 usan un código público. Una coalición que sabe qué índices le tocaron conoce sus palabras y
/// puede escribir la del inocente donde sus copias difieren.
fn formatos_viejos(n: usize) -> String {
    let t = imagen::umbral_ciego(1, 1);
    let mut acusados = 0;
    let mut abstenidos = 0;
    for i in 0..n {
        let mut r = Rng::con_semilla(0x1E0C_1000_0000 + i as u64);
        let v: Vec<u16> = (0..3).map(|_| (r.siguiente() % 1024) as u16).collect();
        let w: Vec<Vec<i8>> = v.iter().map(|j| ecc::codificar_valor(*j)).collect();
        let z: Vec<f32> = (w[0].iter().zip(&w[1]).zip(&w[2]))
            .map(|((a, b), o)| if a == b { *a as f32 } else { 4.0 * *o as f32 })
            .collect();
        let Some(p) = ecc::puntajes(&z) else { continue };
        if ecc::mezcla_ambigua(&p) {
            abstenidos += 1;
        } else if p[v[2] as usize] >= t && v[2] != v[0] && v[2] != v[1] {
            acusados += 1;
        }
    }
    format!("Formatos 1 y 2, coalición de 2 que conoce sus índices: acusa al inocente elegido en {acusados} de {n}; el detector se abstiene en {abstenidos}.")
}
