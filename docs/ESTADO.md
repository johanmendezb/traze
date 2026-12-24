# Estado y arranque

Lee esto primero en cada sesión nueva, luego [ROADMAP.md](ROADMAP.md) y [BACKLOG.md](BACKLOG.md).

## Dónde va (2026-12-23)

- H0, H1 y H2 cerrados en la rama `desarrollo`. H1 ya se subió y su CI pasó (10 min 25 s).
  El cierre de H2 falta por subir.
- Se puede marcar una imagen y detectar al comprador con el original o sin él, tras recorte, escala,
  rotación, volteo, JPEG y varias combinaciones. Sin el original hace falta el identificador de contenido
  o una lista de candidatos (DEC-028).
- Benchmark completo (10.000 pruebas por fila y modo, semilla 20261213): 36 filas en meta y 0 falsas. La
  peor es escala con JPEG en ciego, 98,99 % de aciertos. PSNR medio 45,65 dB, SSIM medio 0,9866. En 12 MP,
  marcar toma 16 ms y detectar a ciegas entre 20 y 319 ms, en un hilo.
- Tamaños reales medidos aparte: 1080x1350 con 2.000 pruebas por fila y 4000x3000 con 120.
- Se marca con el formato de carga v2. La v1 se sigue detectando con el original.
- Verificado con fmt, clippy, `cargo test --workspace` y `traze-bench --exigir-metas`. Las doradas pasan
  en macOS ARM y en Linux x86-64.
- Repositorio: github.com/johanmendezb/traze.

## H3 en curso

- Hecho: código de Tardos, formato de carga v3, ataques de mezcla, filas del benchmark, prototipos y
  pruebas (también en Linux x86-64).
- Falta: corrida de calibración, corrida completa, tamaños reales y documentos de cierre.

## Qué sigue, en orden

1. Push de `desarrollo` y ver la CI en verde. La primera corrida con H2 tardó 8 min 13 s y falló por una
   muestra corta, no por el detector; ya está corregido.
2. H3, Tardos. Usa el formato de carga v3. Calibrar el umbral con semillas de calibración, con registros
   fallidos y archivos limpios incluidos.
3. Prototipos comparativos de E8 que H1 dejó abiertos.
4. Antes de H5: reducir y comprimir a la vez rompe el modo ciego (0,5× con JPEG 75 detecta 17 %). Es lo
   que hace una red de mensajería.

## Lecciones

- Un puntaje alto no es evidencia si no se midió sobre inocentes: probar siempre llave equivocada,
  original equivocado y registro forzado a fallar.
- 256x256 esconde fallos de registro. Todo cambio ahí se prueba también con `--tamanos`.
- Los valores redondos de una tabla pueden caer en la rejilla de búsqueda. Probar también con geometría
  continua al azar.
- La geometría ciega se elige solo con la plantilla. Si se elige mirando la carga, el umbral deja de valer.
- Las pruebas de `core` van optimizadas (`[profile.test]`); sin eso tardan más de un minuto.
- Ajustar parámetros con `--calibracion`, nunca con la semilla de medición.

## Reglas que no se olvidan

- Repositorio aislado: nada de código, nombres ni datos de otros proyectos del dueño.
- Sin secretos en archivos; llaves fuera del repositorio.
- Sin `git stash` pelado (commit WIP), sin `--force`, sin rayas largas, español neutro.
- Las decisiones marcadas "del plan" en [DECISIONES.md](DECISIONES.md) no cambian sin que el dueño
  lo pida.
