//! Métricas en el formato de texto de exposición estándar, escrito a mano (DEC-021). Ninguna etiqueta
//! nombra a un cliente.

use std::{
    collections::BTreeMap,
    fmt::Write,
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Mutex,
    },
    time::Duration,
};

use crate::admision::tomar;

/// Límites superiores de las cubetas de duración, en segundos.
const CUBETAS: [f64; 10] = [0.01, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 15.0, 60.0];

#[derive(Default)]
struct Duraciones {
    /// Sin acumular; la última es la que pasa de todas.
    cubetas: [u64; CUBETAS.len() + 1],
    suma: f64,
}

#[derive(Default)]
pub struct Metricas {
    peticiones: Mutex<BTreeMap<(&'static str, u16), u64>>,
    duraciones: Mutex<BTreeMap<&'static str, Duraciones>>,
    pub con_marca: AtomicU64,
    pub sin_marca: AtomicU64,
    pub calculos: AtomicU64,
    pub abandonados: AtomicU64,
}

impl Metricas {
    pub fn contar(&self, ruta: &'static str, codigo: u16, d: Duration) {
        *tomar(&self.peticiones).entry((ruta, codigo)).or_default() += 1;
        let s = d.as_secs_f64();
        let i = CUBETAS
            .iter()
            .position(|c| s <= *c)
            .unwrap_or(CUBETAS.len());
        let mut m = tomar(&self.duraciones);
        let v = m.entry(ruta).or_default();
        v.cubetas[i] += 1;
        v.suma += s;
    }

    pub fn texto(&self, dentro: usize) -> String {
        let mut s = String::new();
        let cabeza = |s: &mut String, n: &str, tipo: &str, ayuda: &str| {
            let _ = writeln!(s, "# HELP {n} {ayuda}\n# TYPE {n} {tipo}");
        };
        let n = "traze_peticiones_total";
        cabeza(&mut s, n, "counter", "Peticiones por ruta y codigo.");
        for ((r, c), v) in tomar(&self.peticiones).iter() {
            let _ = writeln!(s, "{n}{{ruta=\"{r}\",codigo=\"{c}\"}} {v}");
        }
        let n = "traze_duracion_segundos";
        cabeza(&mut s, n, "histogram", "Duracion de las peticiones.");
        for (r, d) in tomar(&self.duraciones).iter() {
            let mut total = 0;
            for (i, v) in d.cubetas.iter().enumerate() {
                total += v;
                let le = CUBETAS.get(i).map_or("+Inf".into(), |c| c.to_string());
                let _ = writeln!(s, "{n}_bucket{{ruta=\"{r}\",le=\"{le}\"}} {total}");
            }
            let _ = writeln!(s, "{n}_sum{{ruta=\"{r}\"}} {}", d.suma);
            let _ = writeln!(s, "{n}_count{{ruta=\"{r}\"}} {total}");
        }
        let n = "traze_detecciones_total";
        cabeza(&mut s, n, "counter", "Detecciones con y sin marca.");
        for (m, v) in [("si", &self.con_marca), ("no", &self.sin_marca)] {
            let _ = writeln!(s, "{n}{{marca=\"{m}\"}} {}", v.load(Relaxed));
        }
        for (n, tipo, ayuda, v) in [
            (
                "traze_peticiones_dentro",
                "gauge",
                "Peticiones admitidas sin terminar.",
                dentro as u64,
            ),
            (
                "traze_calculos_activos",
                "gauge",
                "Calculos en curso.",
                self.calculos.load(Relaxed),
            ),
            (
                "traze_calculos_abandonados_total",
                "counter",
                "Calculos que siguieron tras cortar la respuesta.",
                self.abandonados.load(Relaxed),
            ),
        ] {
            cabeza(&mut s, n, tipo, ayuda);
            let _ = writeln!(s, "{n} {v}");
        }
        s
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Cada línea es un comentario o `nombre{etiquetas} valor`, y las cubetas son acumuladas.
    #[test]
    fn formato_de_exposicion() {
        let m = Metricas::default();
        m.contar("embed", 200, Duration::from_millis(20));
        m.contar("embed", 200, Duration::from_millis(700));
        m.contar("embed", 429, Duration::from_secs(100));
        let t = m.texto(3);
        for l in t.lines().filter(|l| !l.starts_with("# ")) {
            let (n, v) = l.rsplit_once(' ').unwrap();
            assert!(v.parse::<f64>().is_ok(), "{l}");
            assert!(n.starts_with("traze_"), "{l}");
        }
        for l in [
            "traze_peticiones_total{ruta=\"embed\",codigo=\"200\"} 2",
            "traze_duracion_segundos_bucket{ruta=\"embed\",le=\"0.01\"} 0",
            "traze_duracion_segundos_bucket{ruta=\"embed\",le=\"0.05\"} 1",
            "traze_duracion_segundos_bucket{ruta=\"embed\",le=\"1\"} 2",
            "traze_duracion_segundos_bucket{ruta=\"embed\",le=\"60\"} 2",
            "traze_duracion_segundos_bucket{ruta=\"embed\",le=\"+Inf\"} 3",
            "traze_duracion_segundos_count{ruta=\"embed\"} 3",
            "traze_peticiones_dentro 3",
        ] {
            assert!(t.lines().any(|x| x == l), "falta {l} en\n{t}");
        }
    }
}
