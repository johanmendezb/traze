//! Calibración del umbral con datos. Regla: las semillas de calibración y las de medición nunca se
//! cruzan (DEC-009).

/// Umbral de partida de DEC-008, en sigmas: gaussiana, un archivo y sin contar geometrías.
pub const UMBRAL_INICIAL_SIGMA: f64 = 4.75;

/// Umbral más bajo que deja la tasa de archivos con una acusación falsa en o bajo `objetivo`.
/// `maximos` trae el puntaje del inocente más alto de cada archivo. `None` si no hay datos para
/// afirmar esa tasa (menos de `1 / objetivo` archivos).
pub fn umbral_empirico(maximos: &[f64], objetivo: f64) -> Option<f64> {
    let n = maximos.len();
    let permitidos = (n as f64 * objetivo).floor() as usize;
    if permitidos == 0 {
        return None;
    }
    let mut v = maximos.to_vec();
    v.sort_by(|a, b| b.total_cmp(a));
    // Se acusa con puntaje mayor o igual: el umbral queda justo por encima del primero que sobra.
    v.get(permitidos).map(|u| siguiente(*u))
}

/// El menor número mayor que `x`, que no puede ser negativo. `f64::next_up` pide una MSRV más alta.
fn siguiente(x: f64) -> f64 {
    f64::from_bits(x.max(0.0).to_bits() + 1)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn deja_pasar_exactamente_lo_permitido() {
        let v: Vec<f64> = (0..10_000).map(|i| i as f64 / 1000.0).collect();
        let t = umbral_empirico(&v, 1e-3).unwrap();
        assert_eq!(v.iter().filter(|u| **u >= t).count(), 10);
        assert!(umbral_empirico(&v[..999], 1e-3).is_none());
    }
}
