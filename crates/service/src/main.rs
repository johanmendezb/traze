//! Binario del servicio. Se configura con variables `TRAZE_*`; ver docs/guias/OPERACION.md.

use std::process::ExitCode;

use traze_service::{
    config::Config,
    correr,
    registro::{Evento, Registro},
};

fn main() -> ExitCode {
    // El mensaje de un pánico podría traer datos de la petición: solo sale dónde fue.
    std::panic::set_hook(Box::new(|p| {
        let (archivo, linea) = p.location().map_or(("", 0), |l| (l.file(), l.line()));
        Registro::default().anotar(Evento::Panico { archivo, linea });
    }));
    let cfg = match Config::del_entorno(|n| std::env::var(n).ok()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("traze-service: {e}");
            return ExitCode::from(2);
        }
    };
    if let Err(e) = correr(cfg, Registro::default(), |_| ()) {
        eprintln!("traze-service: {e}");
        return ExitCode::from(3);
    }
    ExitCode::SUCCESS
}
