//! Calibración del umbral con datos empíricos. Regla: las semillas de calibración y las de
//! medición nunca se cruzan (DEC-009).

/// Umbral teórico de partida, en sigmas.
pub const UMBRAL_INICIAL_SIGMA: f64 = 4.75;

/// Devuelve el umbral que deja la tasa de falsas acusaciones en o bajo `objetivo`
/// sobre los puntajes de inocentes y archivos limpios.
pub fn umbral_empirico(_puntajes_inocentes: &[f64], _objetivo: f64) -> f64 {
    unimplemented!("E2: calibración empírica")
}
