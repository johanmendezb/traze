//! Cronómetro de la alineación dentro de una detección. Solo mide: no cambia ningún resultado.

use std::{
    cell::Cell,
    time::{Duration, Instant},
};

thread_local! {
    static ALINEAR: Cell<Duration> = const { Cell::new(Duration::ZERO) };
    static HONDO: Cell<u32> = const { Cell::new(0) };
}

/// Cuenta como alineación lo que pase hasta que se suelte. Las medidas anidadas se cuentan una sola vez.
pub(crate) struct Alineando(Instant);

pub(crate) fn alineando() -> Alineando {
    HONDO.set(HONDO.get() + 1);
    Alineando(Instant::now())
}

impl Drop for Alineando {
    fn drop(&mut self) {
        HONDO.set(HONDO.get() - 1);
        if HONDO.get() == 0 {
            ALINEAR.set(ALINEAR.get() + self.0.elapsed());
        }
    }
}

/// Lo acumulado en este hilo desde la última vez que se preguntó.
pub(crate) fn tomar_alineacion() -> Duration {
    ALINEAR.replace(Duration::ZERO)
}
