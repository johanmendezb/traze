#![allow(dead_code)]
//! Benchmark de Traze. Corre con un solo comando y semilla fija; con `--exigir-metas` sale con
//! código 1 si alguna fila queda bajo su meta (así falla la CI). Formato en docs/BENCHMARK.md.

/// Semilla base publicada. La medición usa semillas derivadas de esta, nunca las de calibración.
pub const SEMILLA_BASE: u64 = 20_261_213;
/// Semillas de calibración: rango separado del de medición (DEC-009).
pub const SEMILLA_CALIBRACION: u64 = 0xCA11_B000_0000_0000;

fn main() {
    eprintln!("traze-bench: esqueleto de la E0, sin filas todavía (E4).");
    std::process::exit(2);
}
