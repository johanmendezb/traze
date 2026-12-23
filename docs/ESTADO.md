# Estado y arranque

Lee esto primero en cada sesión nueva, luego [ROADMAP.md](ROADMAP.md) y [BACKLOG.md](BACKLOG.md).

## Dónde va (2026-12-23)

- E0 casi cerrada: workspace de seis crates con tipos y firmas, documentos de arquitectura y
  planeación, CI escrita.
- Compila con cargo 1.100.1. Verificado con `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` (2 pruebas de
  `core::rng`, el resto sin pruebas todavía).
- Las dependencias entre crates internos se agregan cuando se usan (cargo avisa de las que sobran):
  `bench` sumará `traze-core`, `traze-synth` y `traze-attacks` en la E4; `cli` y `service` sumarán
  `traze-core` en la E5 y la E6.
- Repositorio: github.com/johanmendezb/traze.

## Qué sigue, en orden

1. Hecho 2026-12-23: nombre definitivo Traze, primer commit y repositorio público.
2. H1: generador sintético, YCbCr, DCT, máscara, espectro ensanchado, código corrector, registro
   informado, ataques de recorte, escala y JPEG, primera tabla.

## Reglas que no se olvidan

- Repositorio aislado: nada de código, nombres ni datos de otros proyectos del dueño.
- Sin secretos en archivos; llaves fuera del repositorio.
- Sin `git stash` pelado (commit WIP), sin `--force`, sin rayas largas, español neutro.
- Las decisiones marcadas "del plan" en [DECISIONES.md](DECISIONES.md) no cambian sin que el dueño
  lo pida.
