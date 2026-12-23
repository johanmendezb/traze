# Definición de terminado

Una casilla de [BACKLOG.md](BACKLOG.md) se marca `[x]` solo cuando cumple todo lo de su nivel. Si algo
no se cumple, la tarea sigue abierta o se cierra con la excepción escrita en la nota del hito.

## Tarea

- El criterio "Hecho" de la tarea se verificó y el comando que lo verifica está escrito en el commit o
  en la nota.
- `cargo fmt --all -- --check` en verde.
- `cargo clippy --workspace --all-targets -- -D warnings` sin advertencias.
- `cargo test --workspace` en verde, con al menos una prueba nueva que falla sin el cambio.
- Funciones y tipos públicos nuevos con rustdoc que explica el porqué y cita la decisión (DEC-nnn) si
  aplica.
- Sin `unwrap` ni `expect` en caminos de producción salvo invariantes comentados.
- Sin `unsafe` fuera del módulo SIMD (DEC-019).
- Sin secretos, medios ni salidas del benchmark en el commit.
- Ninguna dependencia nueva fuera de DEC-001.
- Si la tarea cambia una salida determinista, las doradas se actualizaron a propósito con el motivo en
  el commit (DEC-020).

## Historia

- Todas sus tareas cumplen la definición de tarea.
- Corrida rápida del benchmark (`--rapido --exigir-metas`) sin retroceso de más de 1 punto en
  ninguna fila existente (DEC-023).
- Si la historia toca entradas externas (archivos, HTTP, llaves), tiene su objetivo de fuzzing o su
  prueba de límites.
- Si la historia toca seguridad o llaves, el modelo de amenazas se revisó.
- Documentos afectados al día: BACKLOG (casillas), DECISIONES (ampliaciones), bitácora de
  investigación si hubo experimento.
- Nota corta de qué falló en el camino, aunque se haya resuelto.

## Hito

- Todas sus historias cumplen la definición de historia.
- Corrida completa del benchmark (10.000 pruebas por fila, 1.000 compradores) con la tabla del hito
  llena en [ROADMAP.md](ROADMAP.md) y la diferencia contra el hito anterior.
- Filas bajo meta marcadas con la causa escrita; la meta no se bajó.
- Invisibilidad y velocidad medidas y escritas.
- Riesgos del hito revisados en [RIESGOS.md](RIESGOS.md).
- `cargo doc --no-deps` sin advertencias.
- CHANGELOG con la entrada del hito (desde H1).
- ESTADO.md actualizado con qué quedó, cómo se verificó y qué sigue.
- Nota de qué falló y por qué, incluida la revisión de hipótesis de la bitácora (E8-T014).
- `grep -rn` del carácter raya larga sobre `docs` y `README.md` sin resultados.
