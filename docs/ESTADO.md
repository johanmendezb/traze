# Estado y arranque

Lee esto primero en cada sesión nueva, luego [ROADMAP.md](ROADMAP.md) y [BACKLOG.md](BACKLOG.md).

## Dónde va (2026-12-23)

- E0 cerrada. H1 hecha en `main` (commits `b449bd1` a `53e0f37`, sin push): generador sintético,
  YCbCr, DCT, máscara con reparto concentrado, espectro ensanchado con mosaico, RM(1,9) con
  decodificación suave, derivación SipHash-2-4, FFT, registro por correlación de fase, remuestreo
  propio, PSNR y SSIM, ataques de recorte, escala y JPEG, benchmark y CLI `embed` y `detect`.
- Benchmark completo de H1 (10.000 pruebas por fila, semilla 20261213): las 11 filas con 100 % de
  aciertos y 0 falsas, y la fila de archivo limpio con 0 falsas. PSNR medio 45,65 dB, SSIM medio
  0,9865, peor escena textura 41,40 dB. Marcar 12 MP: 18 ms en un hilo. Detalle, decisiones y
  fallos en [notas/H1.md](notas/H1.md).
- Verificado con `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D
  warnings` y `cargo test --workspace` (55 pruebas: 45 en core, 4 en attacks, 3 en synth, 3 en
  bench), y `traze-bench --exigir-metas` con salida 0.
- Pendiente del orquestador: pasar el código corrector a DEC-007 y la derivación a DEC-011 (texto
  listo en la nota) y copiar la tabla a la sección H1 de ROADMAP.md.
- Repositorio: github.com/johanmendezb/traze.

## Qué sigue, en orden

1. Hecho 2026-12-23: nombre definitivo Traze, primer commit y repositorio público.
2. Hecho 2026-12-23: H1 (ver la nota).
3. H2, resincronización ciega: plantilla de Fourier, log-polar y traslación por el mosaico de
   32x32 bloques. Antes de acusar en modo ciego hace falta verificar la geometría: en H1 un
   registro equivocado produjo falsas acusaciones con puntaje alto (nota H1, fallo 3).
4. H3, Tardos: calibrar el umbral con semillas de calibración incluyendo registros fallidos y
   archivos limpios.

## Reglas que no se olvidan

- Repositorio aislado: nada de código, nombres ni datos de otros proyectos del dueño.
- Sin secretos en archivos; llaves fuera del repositorio.
- Sin `git stash` pelado (commit WIP), sin `--force`, sin rayas largas, español neutro.
- Las decisiones marcadas "del plan" en [DECISIONES.md](DECISIONES.md) no cambian sin que el dueño
  lo pida.
