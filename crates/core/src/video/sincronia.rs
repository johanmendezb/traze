//! Emparejamiento de cuadros contra el original (modo informado).
//!
//! El rasgo de un cuadro es su luminancia media en una rejilla de 16x9 celdas sobre el rectángulo del
//! original que cubre la copia. Un camino de costo mínimo por programación dinámica asigna un cuadro del
//! original a cada cuadro de la copia: avanzar es gratis, saltar cuesta lo mismo a cualquier distancia.
//! Así caben los cuadros perdidos, el cambio de ritmo y las escenas en otro orden.

use crate::{registro::Geometria, PlanoY};

const CX: usize = 16;
const CY: usize = 9;
pub(crate) const CELDAS: usize = CX * CY;
pub(crate) type Rasgo = [f32; CELDAS];

/// Imagen integral de un cuadro reducido, para promediar cualquier rectángulo en pocas operaciones.
pub(crate) struct Miniatura {
    ancho: usize,
    alto: usize,
    /// Tamaño del cuadro completo.
    lados: (usize, usize),
    /// `(ancho + 1) x (alto + 1)`.
    integral: Vec<f32>,
}

/// Lado mayor de una miniatura.
const LADO: usize = 160;

impl Miniatura {
    pub(crate) fn nueva(p: &PlanoY) -> Self {
        let q = p.ancho.max(p.alto).div_ceil(LADO);
        let (w, h) = (p.ancho.div_ceil(q), p.alto.div_ceil(q));
        // El último bloque de cada eje puede ser más corto: la suma se guarda por píxel del cuadro y el
        // promedio divide por el área real.
        let mut int = vec![0f32; (w + 1) * (h + 1)];
        let mut fila = vec![0f32; w];
        for y in 0..h {
            fila.fill(0.0);
            for f in p.datos[y * q * p.ancho..((y + 1) * q).min(p.alto) * p.ancho].chunks(p.ancho) {
                for (s, c) in fila.iter_mut().zip(f.chunks(q)) {
                    // Resta la mitad del rango para no perder precisión en la suma acumulada.
                    *s += c.iter().map(|v| v - 128.0).sum::<f32>();
                }
            }
            let mut s = 0.0;
            for x in 0..w {
                s += fila[x];
                int[(y + 1) * (w + 1) + x + 1] = int[y * (w + 1) + x + 1] + s;
            }
        }
        Self {
            ancho: w,
            alto: h,
            lados: (p.ancho, p.alto),
            integral: int,
        }
    }

    /// Promedio de cada celda de la rejilla en un rectángulo dado en píxeles del cuadro completo.
    pub(crate) fn rasgo(&self, x0: f64, y0: f64, ancho: f64, alto: f64) -> Rasgo {
        let q = self.lados.0.max(self.lados.1).div_ceil(LADO) as f64;
        // Coordenada de la integral: los bloques miden q píxeles, salvo el último.
        let nodo = |v: f64, lado: usize, n: usize| {
            let v = v.clamp(0.0, lado as f64);
            let i = ((v / q) as usize).min(n - 1);
            let largo = (lado as f64 - i as f64 * q).min(q);
            (i, ((v - i as f64 * q) / largo) as f32)
        };
        let xs: [_; CX + 1] = std::array::from_fn(|i| {
            nodo(x0 + ancho * i as f64 / CX as f64, self.lados.0, self.ancho)
        });
        let ys: [_; CY + 1] = std::array::from_fn(|i| {
            nodo(y0 + alto * i as f64 / CY as f64, self.lados.1, self.alto)
        });
        let w = self.ancho + 1;
        let mut nodos = [[0f32; CX + 1]; CY + 1];
        for (fila, (j, fy)) in nodos.iter_mut().zip(&ys) {
            for (n, (i, fx)) in fila.iter_mut().zip(&xs) {
                let a = &self.integral[j * w + i..][..2];
                let b = &self.integral[(j + 1) * w + i..][..2];
                let (u, v) = (a[0] + (a[1] - a[0]) * fx, b[0] + (b[1] - b[0]) * fx);
                *n = u + (v - u) * fy;
            }
        }
        let area = (ancho * alto / CELDAS as f64) as f32;
        std::array::from_fn(|k| {
            let (x, y) = (k % CX, k / CX);
            (nodos[y + 1][x + 1] - nodos[y][x + 1] - nodos[y + 1][x] + nodos[y][x]) / area
        })
    }

    pub(crate) fn rasgo_en(&self, g: &Geometria) -> Rasgo {
        self.rasgo(g.dx as f64, g.dy as f64, g.ancho as f64, g.alto as f64)
    }

    pub(crate) fn rasgo_entero(&self) -> Rasgo {
        self.rasgo(0.0, 0.0, self.lados.0 as f64, self.lados.1 as f64)
    }
}

/// Error cuadrático medio entre dos rasgos.
pub(crate) fn distancia(a: &Rasgo, b: &Rasgo) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum::<f32>() / CELDAS as f32
}

/// Costo de saltar, en niveles al cuadrado. Un cuadro bien emparejado queda muy por debajo.
const SALTO: f32 = 6.0;
/// Costo por cuadro de diferencia con el avance esperado: solo desempata entre cuadros iguales.
const DESVIO: f32 = 0.002;

/// Cuadro del original para cada cuadro de la copia, por programación dinámica.
///
/// `posiciones` es el número de orden de cada cuadro de la copia (puede ser una muestra) y `paso` cuántos
/// cuadros separan los rasgos del original. Devuelve índices de `original`.
pub(crate) fn emparejar(
    copia: &[Rasgo],
    posiciones: &[usize],
    original: &[Rasgo],
    paso: usize,
) -> Vec<usize> {
    let n = original.len();
    if n == 0 || copia.is_empty() {
        return Vec::new();
    }
    let mut costo: Vec<f32> = original.iter().map(|o| distancia(&copia[0], o)).collect();
    let mut previos: Vec<Vec<u32>> = Vec::with_capacity(copia.len());
    for i in 1..copia.len() {
        let esperado = (posiciones[i] - posiciones[i - 1]).div_ceil(paso);
        let (mejor, minimo) =
            (costo.iter().enumerate()).fold(
                (0, f32::MAX),
                |m, (j, c)| if *c < m.1 { (j, *c) } else { m },
            );
        // Avances que no son un salto: de repetir el cuadro a perder dos de cada tres.
        let ventana = 3 * esperado + 2;
        let mut nuevo = vec![0f32; n];
        let mut de = vec![0u32; n];
        for j in 0..n {
            let mut m = (minimo + SALTO, mejor);
            for a in j.saturating_sub(ventana)..=j {
                let c = costo[a] + DESVIO * ((j - a) as f32 - esperado as f32).abs();
                if c < m.0 {
                    m = (c, a);
                }
            }
            nuevo[j] = m.0 + distancia(&copia[i], &original[j]);
            de[j] = m.1 as u32;
        }
        // El costo solo importa en diferencias: restar el mínimo evita que crezca sin fin.
        let base = nuevo.iter().copied().fold(f32::MAX, f32::min);
        nuevo.iter_mut().for_each(|c| *c -= base);
        costo = nuevo;
        previos.push(de);
    }
    let mut j = (costo.iter().enumerate())
        .fold(
            (0, f32::MAX),
            |m, (j, c)| if *c < m.1 { (j, *c) } else { m },
        )
        .0;
    let mut camino = vec![j; copia.len()];
    for i in (1..copia.len()).rev() {
        j = previos[i - 1][j] as usize;
        camino[i - 1] = j;
    }
    camino
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn rasgo_igual_al_promedio_directo() {
        let mut r = Rng::con_semilla(1);
        for (w, h) in [(163, 95), (480, 270), (1000, 333)] {
            let mut p = PlanoY::nuevo(w, h);
            // Constante por bloques de la miniatura: ahí la interpolación es exacta.
            let q = w.max(h).div_ceil(LADO);
            let t: Vec<f32> = (0..200 * 200)
                .map(|_| r.uniforme() as f32 * 255.0)
                .collect();
            for y in 0..h {
                for x in 0..w {
                    p.datos[y * w + x] = t[y / q * 200 + x / q];
                }
            }
            let g = Geometria {
                dx: w / 7,
                dy: h / 5,
                ancho: 16 * (w / 40),
                alto: 9 * (h / 20),
            };
            let f = Miniatura::nueva(&p).rasgo_en(&g);
            let (cw, ch) = (g.ancho / CX, g.alto / CY);
            for k in 0..CELDAS {
                let (x0, y0) = (g.dx + k % CX * cw, g.dy + k / CX * ch);
                let m = p.recorte(x0, y0, cw, ch).datos.iter().sum::<f32>() / (cw * ch) as f32;
                assert!((m - f[k] - 128.0).abs() < 0.2, "{m} {}", f[k] + 128.0);
            }
        }
    }

    fn rasgos(n: usize) -> Vec<Rasgo> {
        // Escenas de 40 cuadros que cambian de a poco.
        let mut r = Rng::con_semilla(9);
        let mut v = Vec::new();
        let mut a = [0f32; CELDAS];
        let mut d = [0f32; CELDAS];
        for i in 0..n {
            if i % 40 == 0 {
                a.iter_mut().for_each(|x| *x = 200.0 * r.uniforme() as f32);
                d.iter_mut()
                    .for_each(|x| *x = 2.0 * r.uniforme() as f32 - 1.0);
            }
            a.iter_mut().zip(&d).for_each(|(a, d)| *a += d);
            v.push(a);
        }
        v
    }

    #[test]
    fn camino_exacto_con_perdidas_repeticiones_y_saltos() {
        let o = rasgos(200);
        let mut r = Rng::con_semilla(3);
        let perdidas: Vec<usize> = (0..200).filter(|_| r.uniforme() > 0.3).collect();
        let lento: Vec<usize> = (0..250).map(|i| i * 4 / 5).collect();
        let saltos: Vec<usize> = (120..160).chain(0..40).chain(80..120).collect();
        for verdad in [perdidas, lento, saltos] {
            let c: Vec<Rasgo> = verdad
                .iter()
                .map(|j| o[*j].map(|v| v + 0.4 * r.uniforme() as f32))
                .collect();
            let pos: Vec<usize> = (0..c.len()).collect();
            assert_eq!(emparejar(&c, &pos, &o, 1), verdad);
        }
        assert!(emparejar(&[], &[], &o, 1).is_empty());
    }
}
