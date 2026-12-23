# Estado y arranque

Lee esto primero en cada sesión nueva, luego [ROADMAP.md](ROADMAP.md) y [BACKLOG.md](BACKLOG.md).

## Dónde va (2026-12-23)

- H0 y H1 cerrados en la rama `desarrollo`, sin push. H1 cubre marcar una imagen y detectar con el
  original tras recorte, escala, JPEG y sus combinaciones.
- Benchmark completo (10.000 pruebas por fila, semilla 20261213): 21 filas en meta y 0 falsas. La peor es
  recorte con escala, 98,34 % de aciertos. PSNR medio 45,65 dB, SSIM medio 0,9865. Marcar 12 MP toma 20
  ms en un hilo.
- Tamaños reales medidos aparte: 1080x1350 con 2.000 pruebas por fila y 4000x3000 con 120, 0 falsas.
- La primera tabla de H1 escondía tres defectos del detector, ya corregidos. Leer la sección "Revisión
  adversa" de [notas/H1.md](notas/H1.md) antes de tocar el puntaje o el código corrector.
- Verificado con fmt, clippy, `cargo test --workspace` y `traze-bench --exigir-metas`. Las doradas pasan
  en macOS ARM y en Linux x86-64.
- Repositorio: github.com/johanmendezb/traze.

## Qué sigue, en orden

1. Push de `desarrollo` y ver la CI en verde: es la primera vez que corre el benchmark rápido.
2. H2, resincronización ciega. Dos cosas que H1 deja decididas: el detector ciego necesita el
   identificador de contenido o una lista de candidatos, y cada geometría que se pruebe sube el umbral
   (`ecc::umbral`).
3. Prototipos comparativos de E8 que H1 dejó abiertos.
4. H3, Tardos: calibrar el umbral con semillas de calibración, con registros fallidos y archivos
   limpios incluidos.

## Lecciones

- Un puntaje alto no es evidencia si no se midió sobre inocentes: probar siempre llave equivocada,
  original equivocado y registro forzado a fallar.
- 256x256 esconde fallos de registro. Todo cambio ahí se prueba también con `--tamanos`.
- Ajustar parámetros con `--calibracion`, nunca con la semilla de medición.

## Reglas que no se olvidan

- Repositorio aislado: nada de código, nombres ni datos de otros proyectos del dueño.
- Sin secretos en archivos; llaves fuera del repositorio.
- Sin `git stash` pelado (commit WIP), sin `--force`, sin rayas largas, español neutro.
- Las decisiones marcadas "del plan" en [DECISIONES.md](DECISIONES.md) no cambian sin que el dueño
  lo pida.
