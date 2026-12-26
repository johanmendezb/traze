//! Remuestreo propio y separable: triangular, bicúbico y Lanczos-3. Lo usa la realineación del modo
//! informado. El ataque de escala del benchmark usa otra implementación, la del crate `image`, para
//! que el detector no parta con ventaja (riesgo R-11). Convención de centros de píxel: la muestra de salida `i` cae en
//! `(i + 0.5) * entrada / salida - 0.5` de la entrada, así que escalar por `s` y luego por `1/s`
//! vuelve a la rejilla original sin desplazamiento.

use crate::{mate, PlanoY};

/// Núcleo de interpolación. Al reducir, todos se ensanchan para filtrar el aliasing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Nucleo {
    /// Bilineal.
    Triangular,
    /// Catmull-Rom.
    Bicubico,
    Lanczos3,
}

impl Nucleo {
    pub(crate) const TODOS: [Self; 3] = [Self::Triangular, Self::Bicubico, Self::Lanczos3];

    fn radio(self) -> f64 {
        match self {
            Self::Triangular => 1.0,
            Self::Bicubico => 2.0,
            Self::Lanczos3 => 3.0,
        }
    }

    fn valor(self, x: f64) -> f64 {
        let x = x.abs();
        if x >= self.radio() {
            return 0.0;
        }
        match self {
            Self::Triangular => 1.0 - x,
            Self::Bicubico if x < 1.0 => (1.5 * x - 2.5) * x * x + 1.0,
            Self::Bicubico => ((-0.5 * x + 2.5) * x - 4.0) * x + 2.0,
            Self::Lanczos3 if x < 1e-9 => 1.0,
            Self::Lanczos3 => {
                let p = std::f64::consts::PI * x;
                3.0 * mate::seno(p) * mate::seno(p / 3.0) / (p * p)
            }
        }
    }
}

struct Pesos {
    inicio: Vec<usize>,
    pesos: Vec<Vec<f32>>,
}

fn pesos_eje(entrada: usize, salida: usize, nucleo: Nucleo) -> Pesos {
    let escala = salida as f64 / entrada as f64;
    let estirar = if escala < 1.0 { 1.0 / escala } else { 1.0 };
    let soporte = estirar * nucleo.radio();
    let mut inicio = Vec::with_capacity(salida);
    let mut pesos = Vec::with_capacity(salida);
    for i in 0..salida {
        let c = (i as f64 + 0.5) / escala - 0.5;
        let a = (c - soporte).floor() as isize + 1;
        let b = (c + soporte).ceil() as isize - 1;
        let mut w = Vec::new();
        let mut idx = Vec::new();
        for j in a..=b.max(a) {
            let p = nucleo.valor((j as f64 - c) / estirar);
            if p != 0.0 {
                w.push(p);
                idx.push(j.clamp(0, entrada as isize - 1) as usize);
            }
        }
        if w.is_empty() {
            w.push(1.0);
            idx.push((c.round() as isize).clamp(0, entrada as isize - 1) as usize);
        }
        let suma: f64 = w.iter().sum();
        // Guardamos pesos densos desde el índice mínimo para un bucle simple.
        let lo = *idx.iter().min().unwrap();
        let hi = *idx.iter().max().unwrap();
        let mut denso = vec![0f32; hi - lo + 1];
        for (p, j) in w.iter().zip(&idx) {
            denso[j - lo] += (p / suma) as f32;
        }
        inicio.push(lo);
        pesos.push(denso);
    }
    Pesos { inicio, pesos }
}

/// Redimensiona un plano de `ancho x alto` a `nuevo_ancho x nuevo_alto`.
pub(crate) fn redimensionar(
    datos: &[f32],
    ancho: usize,
    alto: usize,
    nuevo_ancho: usize,
    nuevo_alto: usize,
    nucleo: Nucleo,
) -> Vec<f32> {
    assert_eq!(datos.len(), ancho * alto);
    let px = pesos_eje(ancho, nuevo_ancho, nucleo);
    let py = pesos_eje(alto, nuevo_alto, nucleo);
    // Horizontal.
    let mut tmp = vec![0f32; nuevo_ancho * alto];
    for y in 0..alto {
        let fila = &datos[y * ancho..(y + 1) * ancho];
        let dst = &mut tmp[y * nuevo_ancho..(y + 1) * nuevo_ancho];
        for (x, d) in dst.iter_mut().enumerate() {
            let s = px.inicio[x];
            *d = px.pesos[x].iter().zip(&fila[s..]).map(|(w, v)| w * v).sum();
        }
    }
    // Vertical.
    let mut out = vec![0f32; nuevo_ancho * nuevo_alto];
    for y in 0..nuevo_alto {
        let s = py.inicio[y];
        let dst = &mut out[y * nuevo_ancho..(y + 1) * nuevo_ancho];
        for (k, w) in py.pesos[y].iter().enumerate() {
            let fila = &tmp[(s + k) * nuevo_ancho..(s + k + 1) * nuevo_ancho];
            for (d, v) in dst.iter_mut().zip(fila) {
                *d += w * v;
            }
        }
    }
    out
}

pub(crate) fn redimensionar_plano(
    y: &PlanoY,
    nuevo_ancho: usize,
    nuevo_alto: usize,
    nucleo: Nucleo,
) -> PlanoY {
    if (nuevo_ancho, nuevo_alto) == (y.ancho, y.alto) {
        return y.clone();
    }
    PlanoY {
        ancho: nuevo_ancho,
        alto: nuevo_alto,
        datos: redimensionar(&y.datos, y.ancho, y.alto, nuevo_ancho, nuevo_alto, nucleo),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn identidad_y_constante() {
        let d: Vec<f32> = (0..64).map(|i| i as f32).collect();
        let k = vec![77f32; 30 * 20];
        for n in Nucleo::TODOS {
            for (a, b) in d.iter().zip(&redimensionar(&d, 8, 8, 8, 8, n)) {
                assert!((a - b).abs() < 1e-4);
            }
            for (nw, nh) in [(15, 10), (45, 30), (60, 40), (23, 17)] {
                let r = redimensionar(&k, 30, 20, nw, nh, n);
                assert!(r.iter().all(|v| (v - 77.0).abs() < 1e-3));
            }
        }
    }

    #[test]
    fn subir_y_bajar_un_degradado_conserva_35_db() {
        let y = PlanoY {
            ancho: 96,
            alto: 64,
            datos: (0..96 * 64)
                .map(|i| 30.0 + 1.5 * (i % 96) as f32 + 0.7 * (i / 96) as f32)
                .collect(),
        };
        for n in Nucleo::TODOS {
            let arriba = redimensionar_plano(&y, 192, 128, n);
            let vuelta = redimensionar_plano(&arriba, 96, 64, n);
            let p = crate::metricas::psnr(&y, &vuelta);
            assert!(p > 35.0, "{n:?}: {p}");
        }
    }
}
