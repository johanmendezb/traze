# Roadmap por hitos

Este documento ordena el trabajo de Traze en hitos. El orden de H1 a H6 es el de PLAN.md y no se
cambia: imagen con recorte, escala y JPEG primero; resincronización ciega; colusión; video; pantalla y
mensajería; integración y códec propio. Después vienen dos hitos que el plan original no detallaba y
que un proyecto publicable necesita: H7 (endurecimiento) y H8 (v1.0 pública).

Las tareas concretas de cada hito están en [BACKLOG.md](BACKLOG.md), los riesgos en
[RIESGOS.md](RIESGOS.md) y lo que significa "terminado" en
[DEFINICION-DE-TERMINADO.md](DEFINICION-DE-TERMINADO.md).

## Reglas comunes a todos los hitos

- Un hito cierra con `cargo test --workspace` en verde, clippy sin advertencias, su tabla de
  resultados llena con números reales de la corrida completa, la diferencia contra el hito anterior y
  una nota de qué falló y por qué.
- Si una fila no llega a su meta, el hito cierra igual con la fila marcada y la causa escrita. La meta
  no se baja nunca.
- Ninguna fila de un hito anterior puede retroceder más de 1 punto de aciertos ni subir sus falsas
  sobre la meta (regla de no retroceso, DEC-023).
- Las metas generales son fijas: aciertos ≥95 %, falsas ≤0,1 %, mezclas de 2 y 3 copias ≥80 %, PSNR
  ≥40 dB, SSIM ≥0,98, 12 MP en <300 ms en un núcleo, video 1080p más rápido que el tiempo real, con
  1.000 compradores y al menos 10.000 pruebas por fila.

Convenciones de las tablas (detalle en [BENCHMARK.md](BENCHMARK.md)):
- **Aciertos**: pruebas donde el acusado de mayor puntaje es el comprador real (o uno de los
  coludidos en mezclas).
- **Falsas**: pruebas con al menos un inocente sobre el umbral, incluidos archivos limpios.
- **Margen**: mediana del puntaje del culpable menos el umbral, en σ.
- "-" significa que esa columna no aplica todavía en ese hito.
- Cada parámetro listado con "/" es una fila propia en la tabla real.

## Esfuerzo relativo

| Hito | Nombre | Tamaño | Por qué |
|---|---|---|---|
| H0 | Base del repositorio | S | Hecho. |
| H1 | Rebanada difícil en imagen | XL | Hecho. Casi todo el núcleo de señal nace aquí: color, DCT, máscara, espectro, código corrector, registro, métricas, ataques, synth y bench. |
| H2 | Resincronización ciega | L | Hecho. FFT, plantilla, log-polar y búsqueda; investigación con riesgo alto. |
| H3 | Colusión con Tardos | M | Hecho. Matemática conocida; la dificultad es la calibración y la salida suave degradada. |
| H4 | Video | L | Y4M, palabra en cada cuadro, sincronía de cuadros y velocidad 1080p. |
| H5 | Pantalla y mensajería | L | Simulador de captura creíble y el ataque más duro del plan. |
| H6 | Integración y códec propio | XL | Códec entre cuadros, tres capas, servicio HTTP, contenedor, CI completa. |
| H7 | Endurecimiento | L | Seguridad, fuzzing, rendimiento final, auditoría de dependencias. |
| H8 | v1.0 pública | M | API estable, documento técnico, releases, gobernanza. |

S es cuestión de horas, M de una sesión, L de una a dos sesiones y XL de dos o más.

## Dependencias entre épicas

```mermaid
graph TD
  E0[E0 Base] --> E8[E8 Investigación]
  E0 --> E9[E9 Calidad y pruebas]
  E0 --> E4[E4 Benchmark]
  E8 --> E1[E1 Embebedor]
  E1 --> E2[E2 Detector y acusación]
  E4 --> E3[E3 Ataques]
  E1 --> E3
  E2 --> E4
  E1 --> E5[E5 CLI]
  E2 --> E5
  E1 --> E7[E7 Video]
  E2 --> E7
  E1 --> E10[E10 Rendimiento]
  E7 --> E10
  E11[E11 Seguridad] --> E6[E6 Servicio HTTP]
  E5 --> E6
  E12[E12 API y versionado] --> E5
  E12 --> E6
  E6 --> E13[E13 Observabilidad]
  E6 --> E14[E14 Empaquetado]
  E5 --> E14
  E4 --> E15[E15 Documentación]
  E14 --> E15
  E16[E16 Legal y ética] --> E15
  E17[E17 Gobernanza] --> E14
```

Lectura rápida: la investigación (E8) va un paso delante del embebedor; el benchmark (E4) existe antes
de que haya algo que medir; seguridad (E11) y versionado (E12) se diseñan antes del servicio, no
después.

## Mapa de hitos a épicas

| Hito | Épicas principales | Épicas transversales que avanzan |
|---|---|---|
| H1 | E1, E2, E3, E4, E5 mínima | E8, E9, E10, E12 (formato de carga v1) |
| H2 | E1, E2, E3 | E8, E9, E10 |
| H3 | E2, E3, E4 | E8, E9, E11 (análisis de falsos positivos) |
| H4 | E7, E3 | E9 (fuzzing Y4M), E10 |
| H5 | E3, E7 | E8, E16 |
| H6 | E1 (tres capas), E3, E5, E6 | E11, E12, E13, E14, E15 |
| H7 | E9, E10, E11 | E13, E14, E17 |
| H8 | E12, E15, E16, E17 | E14 |

---

## H0. Base del repositorio (E0). Hecho

**Objetivo:** dejar un repositorio que compila, con reglas, documentos y CI.

**Alcance:** workspace de seis crates con esqueleto de tipos, licencia, README, decisiones, roadmap,
backlog, formato del benchmark, `core::rng` con pruebas, CI de fmt, clippy y test, toolchain
instalado, primer commit (1ed17e4).

**Dependencias:** ninguna.

**Criterios de salida (cumplidos):** `cargo build --workspace` y `cargo test --workspace` en verde en
la CI; pruebas de `core::rng` en verde; documentos escritos.

**Riesgos:** ninguno abierto.

**Entregables:** el commit inicial.

Sin tabla de ataques.

---

## H1. Rebanada difícil en imagen: recorte, escala y JPEG, modo informado

**Objetivo:** demostrar de punta a punta que una huella invisible sobrevive a recorte, escala y JPEG
cuando el detector tiene el original, con la invisibilidad y la velocidad del plan.

**Alcance:**
- `traze-synth`: escenas con semilla (degradados, ruido 1/f, figuras con bordes, texturas finas,
  zonas planas, mezcla).
- `core`: YCbCr, DCT 8x8, máscara perceptual, espectro ensanchado con mosaico, código corrector con
  decodificación suave (DEC-007, se elige con medición), derivación de semillas (DEC-016), registro por
  correlación de fase, PSNR y SSIM.
- Carga: identificador de comprador de 10 bits con corrección dentro del formato de carga versionado
  v1 (DEC-015). Tardos llega en H3.
- `traze-attacks`: recorte, escala con remuestreo propio, JPEG.
- `traze-bench`: corrida rápida y completa, CSV y tabla, `--exigir-metas`.
- `traze-cli`: `embed` y `detect` mínimos en modo informado.
- Calidad: arnés de propiedades propio (DEC-017) y primeras pruebas doradas (DEC-020).

**Fuera:** modo ciego, rotación, Tardos, video, servicio.

**Dependencias:** H0. Dentro del hito: E8 (prototipos numéricos de máscara y código corrector) antes
de fijar E1.

**Criterios de salida medibles:**
- Cada fila de la tabla con aciertos ≥95 % (límite inferior de Wilson) y falsas ≤0,1 % en modo
  informado, 10.000 pruebas por fila.
- PSNR ≥40 dB y SSIM ≥0,98 promediados sobre todas las escenas, y ninguna escena con PSNR <38 dB.
- Embebido de 12 MP en <300 ms en un núcleo (`--release`), medido con el microbenchmark de E10.
- DCT ida y vuelta con error <1e-4; YCbCr ida y vuelta con error ≤1 nivel; 10.000 casos por propiedad.
- Archivos limpios: 0 acusaciones en 10.000 pruebas como objetivo, ≤10 como límite.
- Código corrector elegido y escrito como ampliación de DEC-007 con la medición que lo justifica.

**Riesgos y mitigación:** R-01 (JPEG 50 destruye frecuencias medias), R-02 (zonas planas), R-05
(velocidad 12 MP), R-06 (falsos positivos en limpios), R-11 (remuestreo propio con sesgo). Ver
[RIESGOS.md](RIESGOS.md).

**Entregables:** módulos de `core` listados con rustdoc; `traze-synth`, `traze-attacks` y
`traze-bench` funcionando; primera tabla; bitácora de los prototipos en `docs/investigacion/`; nota del
hito.

| Ataque | Parámetro | Informado: aciertos | Informado: falsas | Informado: margen | Ciego |
|---|---|---|---|---|---|
| Sin ataque | - | 100,00 % | 0,00 % (0) | 15,5 σ | - |
| Recorte | 10 % | 100,00 % | 0,00 % (0) | 14,6 σ | - |
| Recorte | 25 % | 100,00 % | 0,00 % (0) | 13,7 σ | - |
| Recorte | 50 % | 100,00 % | 0,00 % (0) | 11,4 σ | - |
| Escala | 0,5× | 100,00 % | 0,00 % (0) | 15,4 σ | - |
| Escala | 0,75× | 100,00 % | 0,00 % (0) | 15,5 σ | - |
| Escala | 1,5× | 100,00 % | 0,00 % (0) | 15,5 σ | - |
| Escala | 2× | 100,00 % | 0,00 % (0) | 15,5 σ | - |
| JPEG | calidad 95 | 100,00 % | 0,00 % (0) | 15,5 σ | - |
| JPEG | calidad 85 | 100,00 % | 0,00 % (0) | 15,4 σ | - |
| JPEG | calidad 75 | 100,00 % | 0,00 % (0) | 15,3 σ | - |
| JPEG | calidad 50 | 100,00 % | 0,00 % (0) | 15,1 σ | - |
| Recorte + JPEG | 25 % y calidad 75 | 100,00 % | 0,00 % (0) | 12,7 σ | - |
| Escala + JPEG | 0,75× y calidad 75 | 100,00 % | 0,00 % (0) | 12,6 σ | - |
| Recorte + escala | 25 % y 0,75× | 98,34 % | 0,00 % (0) | 13,7 σ | - |
| Escena plana | sin ataque | 100,00 % | 0,00 % (0) | 15,7 σ | - |
| Escena plana | JPEG 75 | 100,00 % | 0,00 % (0) | 15,3 σ | - |
| Archivo limpio | sin marca | - | 0,00 % (0) | - | - |
| Archivo limpio | JPEG 75 | - | 0,00 % (0) | - | - |
| Llave equivocada | JPEG 75 | - | 0,00 % (0) | - | - |
| Original equivocado | sin ataque | - | 0,00 % (0) | - | - |

10.000 pruebas por fila, imágenes de 256x256, semilla 20261213. El margen es la mediana del puntaje
menos el umbral de 6,86 σ; su máximo posible es 15,8 σ.

Invisibilidad: PSNR medio 45,65 dB, SSIM medio 0,9865, peor escena textura (41,40 dB). Embebido de 12 MP:
20 ms en un hilo. Detección informada de 12 MP en un hilo: 0,17 s sin ataque, con JPEG o con recorte;
0,26 s con escala; 0,86 s con recorte y escala; 5,1 a 7,7 s en un archivo limpio, donde agota la
búsqueda.

Tamaños reales, 2.000 y 120 pruebas por fila:

| Ataque | Parámetro | 1080x1350: aciertos (IC 95 %) | Falsas | 4000x3000: aciertos (IC 95 %) | Falsas |
|---|---|---|---|---|---|
| Sin ataque | - | 100,00 % (99,81-100,00 %) | 0 de 2.000 | 100,00 % (96,90-100,00 %) | 0 de 120 |
| Recorte | 50 % | 100,00 % (99,81-100,00 %) | 0 de 2.000 | 100,00 % (96,90-100,00 %) | 0 de 120 |
| Escala | 0,5× | 100,00 % (99,81-100,00 %) | 0 de 2.000 | 100,00 % (96,90-100,00 %) | 0 de 120 |
| JPEG | calidad 50 | 100,00 % (99,81-100,00 %) | 0 de 2.000 | 100,00 % (96,90-100,00 %) | 0 de 120 |
| Recorte + JPEG | 25 % y calidad 75 | 100,00 % (99,81-100,00 %) | 0 de 2.000 | 100,00 % (96,90-100,00 %) | 0 de 120 |
| Escala + JPEG | 0,75× y calidad 75 | 100,00 % (99,81-100,00 %) | 0 de 2.000 | 100,00 % (96,90-100,00 %) | 0 de 120 |
| Recorte + escala | 25 % y 0,75× | 99,15 % (98,64-99,47 %) | 0 de 2.000 | 98,33 % (94,13-99,54 %) | 0 de 120 |
| Escena plana | JPEG 75 | 100,00 % (99,81-100,00 %) | 0 de 2.000 | 100,00 % (96,90-100,00 %) | 0 de 120 |
| Archivo limpio | JPEG 75 | - | 0 de 2.000 | - | 0 de 120 |
| Original equivocado | sin ataque | - | 0 de 2.000 | - | 0 de 120 |

Con 0 falsas, el límite superior de la tasa por fila (95 % de confianza) es 0,15 % en 1080x1350 y 2,5 %
en 4000x3000: esta tabla no demuestra la meta de 0,1 %. La demuestra la de 256x256, donde 10.000
pruebas dejan el límite en 0,03 %. "Recorte + escala" en 12 MP da 118 de 120 y su intervalo empieza en
94,13 %, así que esa muestra no alcanza para afirmar el 95 %.

**Estado 2026-12-23: cerrado.** Se cumplen los criterios de salida medibles. La primera versión de esta
tabla tenía tres defectos que se corrigieron antes de cerrar (detalle en
[la nota de H1](notas/H1.md)). Los prototipos comparativos de E8 no se hicieron; la excepción está en la
nota.

---

## H2. Resincronización ciega

**Objetivo:** detectar sin el original, recuperando escala, rotación y traslación desde la propia
copia.

**Alcance:** FFT 2D propia, plantilla de picos en la magnitud de la DFT sembrada por la llave,
log-polar, búsqueda de escala y rotación, traslación por autocorrelación del mosaico, rotación como
ataque, recortes fuertes y asimétricos, columna del modo ciego.

**Fuera:** perspectiva (llega con pantalla en H5), video.

**Dependencias:** H1 (embebedor, mosaico, bench). E8: prototipo de detección de picos y de la
resolución log-polar antes de integrar.

**Criterios de salida medibles:**
- Todas las filas de H1 más las nuevas con aciertos ≥95 % y falsas ≤0,1 % en ambos modos.
- Escala estimada con error <1 % y rotación con error <0,2° en el 99 % de las pruebas sin JPEG.
- La plantilla no baja el PSNR por debajo de 40 dB ni el SSIM por debajo de 0,98.
- Detección ciega de 12 MP en <2 s en un núcleo (meta interna, no del plan; se documenta si no llega).
- FFT ida y vuelta con error relativo <1e-9 en f64 para tamaños potencia de 2 y mixtos.

**Riesgos y mitigación:** R-03 (picos de la plantilla confundidos con estructura de la escena), R-04
(plantilla visible en zonas planas), R-07 (búsqueda ciega lenta), R-13 (aliasing del log-polar).

**Entregables:** módulos `fft`, `plantilla`, `logpolar`, ampliación de `registro`; tabla con dos
modos; bitácora de la búsqueda.

| Ataque | Parámetro | Ciego: aciertos | Ciego: falsas | Ciego: margen | Informado: aciertos | Informado: falsas | Informado: margen |
|---|---|---|---|---|---|---|---|
| Sin ataque | - | 100,00 % | 0,00 % (0) | 13,6 σ | 100,00 % | 0,00 % (0) | 14,4 σ |
| Recorte | 10 % | 100,00 % | 0,00 % (0) | 13,0 σ | 100,00 % | 0,00 % (0) | 13,4 σ |
| Recorte | 25 % | 100,00 % | 0,00 % (0) | 11,8 σ | 100,00 % | 0,00 % (0) | 12,3 σ |
| Recorte | 50 % | 100,00 % | 0,00 % (0) | 9,3 σ | 100,00 % | 0,00 % (0) | 9,9 σ |
| Escala | 0,5× | 100,00 % | 0,00 % (0) | 12,9 σ | 100,00 % | 0,00 % (0) | 14,3 σ |
| Escala | 0,75× | 99,99 % | 0,00 % (0) | 13,5 σ | 100,00 % | 0,00 % (0) | 14,4 σ |
| Escala | 1,5× | 100,00 % | 0,00 % (0) | 13,6 σ | 100,00 % | 0,00 % (0) | 14,4 σ |
| Escala | 2× | 99,98 % | 0,00 % (0) | 13,6 σ | 100,00 % | 0,00 % (0) | 14,4 σ |
| JPEG | calidad 95 | 100,00 % | 0,00 % (0) | 13,5 σ | 100,00 % | 0,00 % (0) | 14,4 σ |
| JPEG | calidad 85 | 100,00 % | 0,00 % (0) | 13,5 σ | 100,00 % | 0,00 % (0) | 14,3 σ |
| JPEG | calidad 75 | 100,00 % | 0,00 % (0) | 13,2 σ | 100,00 % | 0,00 % (0) | 14,0 σ |
| JPEG | calidad 50 | 100,00 % | 0,00 % (0) | 13,2 σ | 100,00 % | 0,00 % (0) | 14,2 σ |
| Recorte + JPEG | 25 % y calidad 75 | 100,00 % | 0,00 % (0) | 10,3 σ | 100,00 % | 0,00 % (0) | 11,2 σ |
| Escala + JPEG | 0,75× y calidad 75 | 98,99 % | 0,00 % (0) | 8,5 σ | 100,00 % | 0,00 % (0) | 11,3 σ |
| Recorte + escala | 25 % y 0,75× | 99,48 % | 0,00 % (0) | 11,8 σ | 100,00 % | 0,00 % (0) | 11,4 σ |
| Recorte asimétrico | 50 % desde una esquina | 100,00 % | 0,00 % (0) | 9,3 σ | 100,00 % | 0,00 % (0) | 9,9 σ |
| Recorte extremo | 75 % | 100,00 % | 0,00 % (0) | 5,4 σ | 100,00 % | 0,00 % (0) | 5,6 σ |
| Escala anisótropa | 1,0× horizontal y 0,9× vertical | 99,97 % | 0,00 % (0) | 13,6 σ | 100,00 % | 0,00 % (0) | 14,4 σ |
| Rotación | ±1° | 100,00 % | 0,00 % (0) | 13,6 σ | 100,00 % | 0,00 % (0) | 10,3 σ |
| Rotación | ±3° | 99,99 % | 0,00 % (0) | 13,5 σ | 99,99 % | 0,00 % (0) | 13,2 σ |
| Rotación | ±5° | 99,97 % | 0,00 % (0) | 13,5 σ | 99,97 % | 0,00 % (0) | 13,1 σ |
| Rotación + recorte | ±5° y 25 % | 99,71 % | 0,00 % (0) | 11,8 σ | 99,71 % | 0,00 % (0) | 11,4 σ |
| Rotación + escala | ±3° y 0,75× | 100,00 % | 0,00 % (0) | 13,3 σ | 100,00 % | 0,00 % (0) | 13,0 σ |
| Geometría continua al azar | 0,5 a 2× y ±5° | 99,98 % | 0,00 % (0) | 13,4 σ | 99,98 % | 0,00 % (0) | 12,8 σ |
| Volteo horizontal | - | 100,00 % | 0,00 % (0) | 13,6 σ | 100,00 % | 0,00 % (0) | 13,2 σ |
| 100 contenidos candidatos | sin ataque | 100,00 % | 0,00 % (0) | 12,9 σ | - | - | - |
| 100 contenidos candidatos | escala 0,75× y JPEG 75 | 99,04 % | 0,00 % (0) | 7,9 σ | - | - | - |
| Escena plana | sin ataque | 100,00 % | 0,00 % (0) | 13,7 σ | 100,00 % | 0,00 % (0) | 14,4 σ |
| Escena plana | JPEG 75 | 100,00 % | 0,00 % (0) | 13,2 σ | 100,00 % | 0,00 % (0) | 14,0 σ |
| Archivo limpio | sin marca | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| Archivo limpio | JPEG 75 | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| Archivo limpio con plantilla de otra llave | sin ataque | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| Llave equivocada | JPEG 75 | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| Contenido equivocado | sin ataque | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| Registro forzado a fallar | corrimientos, giros y escalas al azar | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| 100 contenidos equivocados | sin ataque | - | 0,00 % (0) | - | - | - | - |

10.000 pruebas por fila y modo, imágenes de 256x256, semilla 20261213. Umbral de 6,59 σ en ciego con un
contenido candidato, 7,25 σ con 100 y 6,97 σ en informado.

Error de estimación en 210.000 pruebas sin JPEG: escala p99 0,20 %, rotación p99 0,108°. Detección ciega
12 MP en un hilo: 20 a 29 ms en copias marcadas y 319 ms en un archivo limpio.

Invisibilidad con la plantilla incluida: PSNR medio 45,65 dB, SSIM medio 0,9866, peor escena textura
(41,40 dB). Embebido de 12 MP: 16 ms en un hilo.

Tamaños reales:

| Ataque | Parámetro | 1080x1350: ciego (IC 95 %) | 1080x1350: informado | 4000x3000: ciego (IC 95 %) | 4000x3000: informado | Falsas |
|---|---|---|---|---|---|---|
| Sin ataque | - | 100,00 % (99,81-100,00 %) | 100,00 % | 100,00 % (96,90-100,00 %) | 100,00 % | 0 |
| Recorte | 50 % | 100,00 % (99,81-100,00 %) | 100,00 % | 100,00 % (96,90-100,00 %) | 100,00 % | 0 |
| Escala | 0,5× | 100,00 % (99,81-100,00 %) | 100,00 % | 100,00 % (96,90-100,00 %) | 100,00 % | 0 |
| JPEG | calidad 50 | 100,00 % (99,81-100,00 %) | 100,00 % | 100,00 % (96,90-100,00 %) | 100,00 % | 0 |
| Recorte + JPEG | 25 % y calidad 75 | 100,00 % (99,81-100,00 %) | 100,00 % | 100,00 % (96,90-100,00 %) | 100,00 % | 0 |
| Escala + JPEG | 0,75× y calidad 75 | 99,95 % (99,72-99,99 %) | 100,00 % | 99,17 % (95,43-99,85 %) | 100,00 % | 0 |
| Recorte + escala | 25 % y 0,75× | 100,00 % (99,81-100,00 %) | 100,00 % | 100,00 % (96,90-100,00 %) | 100,00 % | 0 |
| Recorte extremo | 75 % | 100,00 % (99,81-100,00 %) | 100,00 % | 100,00 % (96,90-100,00 %) | 100,00 % | 0 |
| Rotación + recorte | ±5° y 25 % | 100,00 % (99,81-100,00 %) | 100,00 % | 100,00 % (96,90-100,00 %) | 100,00 % | 0 |
| Geometría continua al azar | 0,5 a 2× y ±5° | 100,00 % (99,81-100,00 %) | 100,00 % | 100,00 % (96,90-100,00 %) | 100,00 % | 0 |
| Volteo horizontal | - | 100,00 % (99,81-100,00 %) | 100,00 % | 100,00 % (96,90-100,00 %) | 100,00 % | 0 |
| Escena plana | JPEG 75 | 100,00 % (99,81-100,00 %) | 100,00 % | 100,00 % (96,90-100,00 %) | 100,00 % | 0 |
| Archivo limpio | JPEG 75 | - | - | - | - | 0 |
| Archivo limpio con plantilla de otra llave | sin ataque | - | - | - | - | 0 |
| Contenido equivocado | sin ataque | - | - | - | - | 0 |
| Registro forzado a fallar | corrimientos, giros y escalas al azar | - | - | - | - | 0 |

2.000 pruebas por fila y modo en 1080x1350 y 120 en 4000x3000. La columna de falsas junta los dos tamaños
y los dos modos. Error p99 de la geometría ciega sin JPEG: escala 0,12 % y rotación 0,064° en 1080x1350;
0,10 % y 0,065° en 4000x3000. PSNR y SSIM medios: 45,97 dB y 0,9871; 46,23 dB y 0,9876.

Con 0 falsas, el límite superior de la tasa por fila (95 % de confianza) es 0,15 % en 1080x1350 y 2,5 % en
4000x3000: esta tabla no demuestra la meta de 0,1 %. La demuestra la de 256x256.

**Estado 2026-12-23: cerrado.** Se cumplen los criterios de salida medibles. En modo informado ninguna fila
de H1 baja, y recorte con escala sube de 98,34 % a 100,00 %. La traslación no sale de la autocorrelación
del mosaico sino de la plantilla (DEC-006, ampliada). Fallos, excepciones y límites en
[la nota de H2](notas/H2.md).

---

## H3. Colusión con Tardos

**Objetivo:** identificar al menos a un coludido real cuando se mezclan 2 o 3 copias, sin subir las
acusaciones falsas.

**Alcance:** código de Tardos simétrico de ~600 bits, puntaje sobre la salida suave, calibración del
umbral con semillas separadas (DEC-009), ataques de mezcla de 2 y 3 copias por promedio y por
regiones. La carga pasa de identificador a palabra de Tardos (formato de carga v3, DEC-015;
la v2 es la plantilla de H2).

**Fuera:** garantía de error para más de 3 coludidos.

**Dependencias:** H2. E8: simulación numérica de Tardos sobre salida suave sin imagen antes de
integrar.

**Criterios de salida medibles:**
- Mezclas de 2 y 3 copias: ≥80 % de pruebas con un coludido real identificado.
- Falsas ≤0,1 % en todas las filas, medido con semillas distintas a las de calibración.
- Filas de copia única de H2 sin retroceso de más de 1 punto.
- Umbral calibrado escrito en la nota del hito junto al teórico de 4,75σ, con el histograma de
  inocentes.
- Detecciones con formato v1 (H1) siguen funcionando con el detector nuevo (prueba dorada).

**Riesgos y mitigación:** R-08 (salida suave degradada rompe la normalidad del puntaje), R-09 (umbral
sobreajustado), R-10 (mezcla por regiones concentra evidencia de un solo coludido).

**Entregables:** módulo `acusar` completo con `calibracion`; histograma de inocentes en la nota;
tabla.

| Ataque | Parámetro | Ciego: aciertos | Ciego: falsas | Ciego: margen | Informado: aciertos | Informado: falsas | Informado: margen |
|---|---|---|---|---|---|---|---|
| Sin ataque | - | 100,00 % | 0,00 % (0) | 13,7 σ | 100,00 % | 0,00 % (0) | 14,8 σ |
| Recorte | 10 % | 100,00 % | 0,00 % (0) | 13,1 σ | 100,00 % | 0,00 % (0) | 13,7 σ |
| Recorte | 25 % | 100,00 % | 0,00 % (0) | 11,8 σ | 100,00 % | 0,00 % (0) | 12,5 σ |
| Recorte | 50 % | 100,00 % | 0,00 % (0) | 9,1 σ | 100,00 % | 0,00 % (0) | 9,8 σ |
| Escala | 0,5× | 100,00 % | 0,00 % (0) | 13,0 σ | 100,00 % | 0,00 % (0) | 14,7 σ |
| Escala | 0,75× | 100,00 % | 0,00 % (0) | 13,6 σ | 100,00 % | 0,00 % (0) | 14,8 σ |
| Escala | 1,5× | 100,00 % | 0,00 % (0) | 13,7 σ | 100,00 % | 0,00 % (0) | 14,9 σ |
| Escala | 2× | 99,96 % | 0,00 % (0) | 13,7 σ | 100,00 % | 0,00 % (0) | 14,8 σ |
| JPEG | calidad 95 | 100,00 % | 0,00 % (0) | 13,6 σ | 100,00 % | 0,00 % (0) | 14,8 σ |
| JPEG | calidad 85 | 100,00 % | 0,00 % (0) | 13,6 σ | 100,00 % | 0,00 % (0) | 14,7 σ |
| JPEG | calidad 75 | 100,00 % | 0,00 % (0) | 13,3 σ | 100,00 % | 0,00 % (0) | 14,4 σ |
| JPEG | calidad 50 | 100,00 % | 0,00 % (0) | 13,2 σ | 100,00 % | 0,00 % (0) | 14,6 σ |
| Recorte + JPEG | 25 % y calidad 75 | 100,00 % | 0,00 % (0) | 10,1 σ | 100,00 % | 0,00 % (0) | 11,3 σ |
| Recorte + JPEG | 50 % y calidad 75 | 100,00 % | 0,00 % (0) | 7,6 σ | 100,00 % | 0,00 % (0) | 8,5 σ |
| Escala + JPEG | 0,75× y calidad 75 | 99,04 % | 0,00 % (0) | 8,3 σ | 100,00 % | 0,00 % (0) | 11,4 σ |
| Recorte + escala | 25 % y 0,75× | 99,48 % | 0,00 % (0) | 11,8 σ | 100,00 % | 0,00 % (0) | 11,4 σ |
| Recorte asimétrico | 50 % desde una esquina | 100,00 % | 0,00 % (0) | 9,1 σ | 100,00 % | 0,00 % (0) | 9,9 σ |
| Recorte extremo | 75 % | 100,00 % | 0,00 % (0) | 5,0 σ | 100,00 % | 0,00 % (0) | 5,4 σ |
| Escala anisótropa | 1,0× horizontal y 0,9× vertical | 99,95 % | 0,00 % (0) | 13,7 σ | 100,00 % | 0,00 % (0) | 14,8 σ |
| Rotación | ±1° | 100,00 % | 0,00 % (0) | 13,7 σ | 100,00 % | 0,00 % (0) | 10,2 σ |
| Rotación | ±3° | 99,99 % | 0,00 % (0) | 13,6 σ | 99,99 % | 0,00 % (0) | 13,3 σ |
| Rotación | ±5° | 99,97 % | 0,00 % (0) | 13,6 σ | 99,97 % | 0,00 % (0) | 13,3 σ |
| Rotación + recorte | ±5° y 25 % | 99,75 % | 0,00 % (0) | 11,8 σ | 99,75 % | 0,00 % (0) | 11,4 σ |
| Rotación + escala | ±3° y 0,75× | 100,00 % | 0,00 % (0) | 13,5 σ | 100,00 % | 0,00 % (0) | 13,1 σ |
| Geometría continua al azar | 0,5 a 2× y ±5° | 99,96 % | 0,00 % (0) | 13,5 σ | 99,96 % | 0,00 % (0) | 13,0 σ |
| Volteo horizontal | - | 100,00 % | 0,00 % (0) | 13,7 σ | 100,00 % | 0,00 % (0) | 13,4 σ |
| 100 contenidos candidatos | sin ataque | 100,00 % | 0,00 % (0) | 13,0 σ | - | - | - |
| 100 contenidos candidatos | escala 0,75× y JPEG 75 | 99,08 % | 0,00 % (0) | 7,6 σ | - | - | - |
| Escena plana | sin ataque | 100,00 % | 0,00 % (0) | 13,9 σ | 100,00 % | 0,00 % (0) | 14,9 σ |
| Escena plana | JPEG 75 | 100,00 % | 0,00 % (0) | 13,4 σ | 100,00 % | 0,00 % (0) | 14,4 σ |
| Mezcla promedio | 2 copias | 100,00 % | 0,00 % (0) | 7,1 σ | 100,00 % | 0,00 % (0) | 8,0 σ |
| Mezcla promedio | 3 copias | 100,00 % | 0,00 % (0) | 4,3 σ | 100,00 % | 0,00 % (0) | 5,1 σ |
| Mezcla por regiones | 2 copias | 100,00 % | 0,00 % (0) | 5,4 σ | 100,00 % | 0,00 % (0) | 6,0 σ |
| Mezcla por regiones | 3 copias | 99,99 % | 0,00 % (0) | 2,5 σ | 100,00 % | 0,00 % (0) | 2,8 σ |
| Mezcla ponderada | 3 copias, pesos 0,6 / 0,3 / 0,1 | 100,00 % | 0,00 % (0) | 8,9 σ | 100,00 % | 0,00 % (0) | 9,8 σ |
| Mezcla + JPEG | 3 copias y calidad 75 | 100,00 % | 0,00 % (0) | 3,4 σ | 100,00 % | 0,00 % (0) | 4,4 σ |
| Mezcla + escala | 2 copias y 0,75× | 100,00 % | 0,00 % (0) | 7,0 σ | 100,00 % | 0,00 % (0) | 8,0 σ |
| Archivo limpio | sin marca | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| Archivo limpio | JPEG 75 | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| Archivo limpio con plantilla de otra llave | sin ataque | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| Llave equivocada | JPEG 75 | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| Contenido equivocado | sin ataque | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| Registro forzado a fallar | corrimientos, giros y escalas al azar | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| 100 contenidos equivocados | sin ataque | - | 0,00 % (0) | - | - | - | - |
| Archivo limpio | 3 limpios mezclados | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| Mezcla con llave equivocada | 3 copias | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| Mezcla con contenido equivocado | 3 copias | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| Mezcla con registro forzado a fallar | 3 copias | - | 0,00 % (0) | - | - | 0,00 % (0) | - |

10.000 pruebas por fila y modo en 256x256, semilla 20261213. Coludidos identificados:

| Mezcla | Parámetro | Ciego: identificados | Ciego: todos | Informado: identificados | Informado: todos |
|---|---|---|---|---|---|
| Mezcla promedio | 2 copias | 2,00 de 2 | 100,00 % | 2,00 de 2 | 100,00 % |
| Mezcla promedio | 3 copias | 3,00 de 3 | 100,00 % | 3,00 de 3 | 100,00 % |
| Mezcla por regiones | 2 copias | 2,00 de 2 | 99,91 % | 2,00 de 2 | 100,00 % |
| Mezcla por regiones | 3 copias | 2,82 de 3 | 83,38 % | 2,98 de 3 | 98,12 % |
| Mezcla ponderada | 3 copias, pesos 0,6 / 0,3 / 0,1 | 2,00 de 3 | 0,08 % | 2,23 de 3 | 22,50 % |
| Mezcla + JPEG | 3 copias y calidad 75 | 3,00 de 3 | 100,00 % | 3,00 de 3 | 100,00 % |
| Mezcla + escala | 2 copias y 0,75× | 2,00 de 2 | 100,00 % | 2,00 de 2 | 100,00 % |

Tamaños reales, 2.000 pruebas por fila en 1080x1350 y 120 en 4000x3000. No alcanzan para afirmar 0,1 % de
falsas por fila:

| Ataque | Parámetro | 1080x1350: ciego | 1080x1350: informado | 4000x3000: ciego | 4000x3000: informado | Falsas |
|---|---|---|---|---|---|---|
| Sin ataque | - | 100,00 % (99,81-100,00) | 100,00 % | 100,00 % (96,90-100,00) | 100,00 % | 0 |
| Recorte | 50 % | 100,00 % (99,81-100,00) | 100,00 % | 100,00 % (96,90-100,00) | 100,00 % | 0 |
| Escala | 0,5× | 100,00 % (99,81-100,00) | 100,00 % | 100,00 % (96,90-100,00) | 100,00 % | 0 |
| JPEG | calidad 50 | 100,00 % (99,81-100,00) | 100,00 % | 100,00 % (96,90-100,00) | 100,00 % | 0 |
| Recorte + JPEG | 25 % y calidad 75 | 100,00 % (99,81-100,00) | 100,00 % | 100,00 % (96,90-100,00) | 100,00 % | 0 |
| Escala + JPEG | 0,75× y calidad 75 | 99,95 % (99,72-99,99) | 100,00 % | 99,17 % (95,43-99,85) | 100,00 % | 0 |
| Recorte + escala | 25 % y 0,75× | 100,00 % (99,81-100,00) | 100,00 % | 100,00 % (96,90-100,00) | 100,00 % | 0 |
| Recorte extremo | 75 % | 100,00 % (99,81-100,00) | 100,00 % | 100,00 % (96,90-100,00) | 100,00 % | 0 |
| Rotación + recorte | ±5° y 25 % | 100,00 % (99,81-100,00) | 100,00 % | 100,00 % (96,90-100,00) | 100,00 % | 0 |
| Geometría continua al azar | 0,5 a 2× y ±5° | 100,00 % (99,81-100,00) | 100,00 % | 100,00 % (96,90-100,00) | 100,00 % | 0 |
| Volteo horizontal | - | 100,00 % (99,81-100,00) | 100,00 % | 100,00 % (96,90-100,00) | 100,00 % | 0 |
| Escena plana | JPEG 75 | 100,00 % (99,81-100,00) | 100,00 % | 100,00 % (96,90-100,00) | 100,00 % | 0 |
| Mezcla promedio | 3 copias | 100,00 % (99,81-100,00) | 100,00 % | 100,00 % (96,90-100,00) | 100,00 % | 0 |
| Mezcla por regiones | 3 copias | 100,00 % (99,81-100,00) | 100,00 % | 100,00 % (96,90-100,00) | 100,00 % | 0 |
| Mezcla ponderada | 3 copias, pesos 0,6 / 0,3 / 0,1 | 100,00 % (99,81-100,00) | 100,00 % | 100,00 % (96,90-100,00) | 100,00 % | 0 |
| Mezcla + JPEG | 3 copias y calidad 75 | 100,00 % (99,81-100,00) | 100,00 % | 100,00 % (96,90-100,00) | 100,00 % | 0 |
| Mezcla + escala | 2 copias y 0,75× | 100,00 % (99,81-100,00) | 100,00 % | 100,00 % (96,90-100,00) | 100,00 % | 0 |
| Archivo limpio | JPEG 75 | - | - | - | - | 0 |
| Archivo limpio con plantilla de otra llave | sin ataque | - | - | - | - | 0 |
| Contenido equivocado | sin ataque | - | - | - | - | 0 |
| Registro forzado a fallar | corrimientos, giros y escalas al azar | - | - | - | - | 0 |
| Archivo limpio | 3 limpios mezclados | - | - | - | - | 0 |
| Mezcla con contenido equivocado | 3 copias | - | - | - | - | 0 |

Umbral en uso: 6,69 σ a ciegas y 7,03 σ con el original (teórico del plan 4,75 σ). Umbral empírico de calibración,
1 en 1.000 sin culpable: 5,51 σ y 5,59 σ. Peor cola de inocentes observada: 6,54 σ. El histograma está en la nota.

**Estado 2026-12-24: cerrado.** Se cumplen los criterios de salida medibles. La mayor baja de una fila de copia
única contra H2 es de 0,02 puntos. Quien aporta 10 % de la mezcla casi nunca se identifica. Se corrigió un
defecto del formato 2 que acusaba a un inocente en mezclas de tres copias. Fallos, excepciones y límites en
[la nota de H3](notas/H3.md).

---

## H4. Video

**Objetivo:** marcar y detectar clips sintéticos con la palabra completa en cada cuadro, resistiendo
cuadros perdidos, cambio de ritmo y recompresión por cuadro, más rápido que el tiempo real.

**Alcance:** lector y escritor Y4M y PNG propios, generador de video sintético (paneo, objetos en
movimiento, cortes), palabra completa en cada cuadro (DEC-014), resincronización de cuadros por rasgos, cuadros
perdidos, cambio de ritmo y JPEG por cuadro, paralelismo por cuadro.

**Fuera:** audio, contenedores MP4 y MOV, Y4M de 10 bits.

**Dependencias:** H3 (palabra de Tardos). E9: fuzzing del lector Y4M antes de cerrar.

**Criterios de salida medibles:**
- Filas con aciertos ≥95 % y falsas ≤0,1 % sobre clips sintéticos de 10 s.
- Marcar 1080p a ≥30 cuadros por segundo en un núcleo.
- Y4M ida y vuelta idéntico byte a byte; 1 millón de entradas mutadas al lector sin pánico ni
  asignación mayor al límite (DEC-024).
- Clip de 3 s identifica al comprador en ≥95 %.

**Riesgos y mitigación:** R-12 (cortes de escena rompen la sincronía), R-14 (1080p lento), R-15 (lector
Y4M vulnerable).

**Entregables:** `video::y4m`, `video`, generador de video en `traze-synth`,
tabla.

| Ataque | Parámetro | Ciego: aciertos | Ciego: falsas | Ciego: margen | Informado: aciertos | Informado: falsas | Informado: margen |
|---|---|---|---|---|---|---|---|
| Sin ataque | - | 100,00 % | 0,00 % (0) | 14,9 σ | 100,00 % | 0,00 % (0) | 15,6 σ |
| Cuadros perdidos | 10 % | 100,00 % | 0,00 % (0) | 15,0 σ | 100,00 % | 0,00 % (0) | 15,6 σ |
| Cuadros perdidos | 30 % | 100,00 % | 0,00 % (0) | 15,0 σ | 100,00 % | 0,00 % (0) | 15,6 σ |
| Cuadros perdidos en ráfaga | 1 s seguido | 100,00 % | 0,00 % (0) | 15,0 σ | 100,00 % | 0,00 % (0) | 15,6 σ |
| Cambio de ritmo | 0,8× | 100,00 % | 0,00 % (0) | 15,0 σ | 100,00 % | 0,00 % (0) | 15,6 σ |
| Cambio de ritmo | 1,25× | 100,00 % | 0,00 % (0) | 14,9 σ | 100,00 % | 0,00 % (0) | 15,6 σ |
| Cambio de cuadros por segundo | 30 a 24 | 100,00 % | 0,00 % (0) | 15,0 σ | 100,00 % | 0,00 % (0) | 15,6 σ |
| JPEG por cuadro | 75 | 100,00 % | 0,00 % (0) | 14,6 σ | 100,00 % | 0,00 % (0) | 15,4 σ |
| JPEG por cuadro | 50 | 100,00 % | 0,00 % (0) | 14,2 σ | 100,00 % | 0,00 % (0) | 15,2 σ |
| Recorte de duración | solo 3 s del clip | 100,00 % | 0,00 % (0) | 14,7 σ | 100,00 % | 0,00 % (0) | 15,4 σ |
| Recorte espacial + escala | 25 % y 0,75× | 100,00 % | 0,00 % (0) | 14,0 σ | 100,00 % | 0,00 % (0) | 14,8 σ |
| Reordenamiento por escenas | 3 cortes permutados | 100,00 % | 0,00 % (0) | 15,0 σ | 100,00 % | 0,00 % (0) | 15,6 σ |
| Todo junto | 3 s, 30 % perdidos, recorte 25 %, escala 0,75× y JPEG 75 | 99,99 % | 0,00 % (0) | 11,4 σ | 100,00 % | 0,00 % (0) | 12,9 σ |
| Mezcla promedio | 2 copias | 100,00 % | 0,00 % (0) | 8,2 σ | 100,00 % | 0,00 % (0) | 8,7 σ |
| Mezcla promedio | 3 copias | 100,00 % | 0,00 % (0) | 5,2 σ | 100,00 % | 0,00 % (0) | 5,7 σ |
| Mezcla por tramos | 2 copias | 100,00 % | 0,00 % (0) | 11,5 σ | 100,00 % | 0,00 % (0) | 12,6 σ |
| Mezcla por tramos | 3 copias | 100,00 % | 0,00 % (0) | 8,8 σ | 100,00 % | 0,00 % (0) | 10,6 σ |
| Clip limpio | sin marca, ataque al azar | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| Llave equivocada | ataque al azar | - | 0,00 % (0) | - | - | 0,00 % (0) | - |
| Contenido equivocado | ataque al azar | - | 0,00 % (0) | - | - | 0,00 % (0) | - |

Clips de 10 s en 480x270, semilla 20261213. Pruebas por fila: 10.000 a ciegas, 3.000 con el original y 3.000 sin
culpable. Con 0 falsas en 3.000 la tasa queda bajo 0,1 % con 95 % de confianza, sin holgura.

Umbral: 6,64 σ en los dos modos. Peor inocente: 6,01 σ sin culpable y 5,61 σ con culpable.

Velocidad 1080p: 859 cuadros por segundo en un núcleo y 4.150 con todos (15 hilos), leyendo y escribiendo Y4M en
memoria. `traze embed` calcula antes el SHA-256 del archivo, a 130 por segundo, y eso lo deja en unos 113.

Lector Y4M: ida y vuelta idéntica y 1 millón de entradas mutadas sin fallos. Parpadeo: la amplitud cambia 1,38 % entre
cuadros con cámara fija y 2,03 % en movimiento.

En 1920x1080, 80 pruebas por fila y 40 sin culpable: 100 % de aciertos y 0 falsas. No alcanza para afirmar 0,1 %.

**Estado 2026-12-24: cerrado.** Se cumplen los criterios de salida medibles. La palabra no se reparte en el tiempo
porque la medición mostró que no conviene. No se ha probado ningún códec real como H.264. Fallos, excepciones y
límites en [la nota de H4](notas/H4.md).

---

## H5. Pantalla y mensajería

**Objetivo:** sobrevivir a los dos caminos reales más comunes de filtración: reenvío por apps de
mensajería y foto o captura de una pantalla.

**Alcance:** simulador de captura de pantalla (perspectiva, moiré, gamma, desenfoque, ruido de
sensor), perfil genérico de app de mensajería (escala al lado largo, JPEG, submuestreo de color),
quitar la marca visible y borrar metadatos, AV1 con rav1e (feature `av1`, solo ataque).

**Fuera:** perfiles con el nombre de apps concretas, cámaras reales.

**Dependencias:** H4. E8: validar que el simulador de pantalla no es trivial ni imposible antes de
medir (bitácora con ejemplos sintéticos).

**Criterios de salida medibles:**
- Cada fila nueva con aciertos ≥95 % y falsas ≤0,1 % en modo ciego.
- Filas de H1 a H4 sin retroceso de más de 1 punto.
- La perspectiva se corrige con error de esquina <1 % del lado en el 99 % de las pruebas.

**Riesgos y mitigación:** R-16 (captura de pantalla imposible con la meta), R-17 (simulador poco
realista da números optimistas), R-18 (rav1e alarga la CI).

**Entregables:** ataques en `traze-attacks`, estimación de perspectiva en `registro`, tabla.

| Ataque | Parámetro | Ciego: aciertos | Ciego: falsas | Ciego: margen | Informado: aciertos | Informado: falsas | Informado: margen | Pruebas (ciego / con original) |
|---|---|---|---|---|---|---|---|---|
| Mensajería | 1080x1350 a 1.280 | 100,00 % | 0,00 % (0) | 12,3 σ | 100,00 % | 0,00 % (0) | 14,3 σ | 10.000 / 3.000 |
| Mensajería | 2000x1500 a 1.280 | 100,00 % | 0,00 % (0) | 14,5 σ | 100,00 % | 0,00 % (0) | 14,7 σ | 10.000 / 3.000 |
| Mensajería doble | 2000x1500 a 1.600 y a 1.280 | 100,00 % | 0,00 % (0) | 14,3 σ | 100,00 % | 0,00 % (0) | 14,6 σ | 10.000 / 3.000 |
| Mensajería + recorte | recorte de 25 % y perfil | 100,00 % | 0,00 % (0) | 12,6 σ | 100,00 % | 0,00 % (0) | 14,4 σ | 10.000 / 3.000 |
| Escala + JPEG | 0,5× y calidad 75 en 1080x1350 | 99,21 % | 0,00 % (0) | 9,0 σ | 100,00 % | 0,00 % (0) | 9,9 σ | 10.000 / 3.000 |
| Captura de pantalla | perspectiva leve (5°) y gamma | 100,00 % | 0,00 % (0) | 14,1 σ | 100,00 % | 0,00 % (0) | 13,8 σ | 10.000 / 3.000 |
| Captura de pantalla | perspectiva fuerte (15°) | 100,00 % | 0,00 % (0) | 14,1 σ | 100,00 % | 0,00 % (0) | 13,8 σ | 10.000 / 3.000 |
| Captura de pantalla | 5° con moiré | 100,00 % | 0,00 % (0) | 14,0 σ | 100,00 % | 0,00 % (0) | 13,7 σ | 10.000 / 3.000 |
| Captura de pantalla | 5° con desenfoque y ruido | 100,00 % | 0,00 % (0) | 12,5 σ | 100,00 % | 0,00 % (0) | 12,2 σ | 10.000 / 3.000 |
| Captura de pantalla + mensajería | 10° con moiré y perfil | 100,00 % | 0,00 % (0) | 11,2 σ | 100,00 % | 0,00 % (0) | 10,9 σ | 10.000 / 3.000 |
| Quitar visible y metadatos | recorte de la banda | 100,00 % | 0,00 % (0) | 13,6 σ | 100,00 % | 0,00 % (0) | 15,1 σ | 10.000 / 3.000 |
| Quitar visible y metadatos | difuminado de la banda | 100,00 % | 0,00 % (0) | 13,6 σ | 100,00 % | 0,00 % (0) | 8,6 σ | 10.000 / 3.000 |
| Archivo limpio | ataque de H5 al azar | - | 0,00 % (0) | - | - | 0,00 % (0) | - | 10.000 / 3.000 |
| Llave equivocada | ataque de H5 al azar | - | 0,00 % (0) | - | - | 0,00 % (0) | - | 10.000 / 3.000 |
| Contenido equivocado | ataque de H5 al azar | - | 0,00 % (0) | - | - | 0,00 % (0) | - | 10.000 / 3.000 |
| AV1 (rav1e) | calidad media (120) | 100,00 % | 0,00 % (0) | 7,3 σ | 100,00 % | 0,00 % (0) | 9,5 σ | 1.000 / 300 |
| AV1 (rav1e) | calidad baja (180) | **11,70 %** | 0,00 % (0) | -2,0 σ | **22,33 %** | 0,00 % (0) | -1,9 σ | 1.000 / 300 |
| Clip limpio tras AV1 | sin marca | - | 0,00 % (0) | - | - | 0,00 % (0) | - | 1.000 / 1.000 |
| Llave equivocada tras AV1 | 120 o 180 | - | 0,00 % (0) | - | - | 0,00 % (0) | - | 1.000 / 1.000 |
| Contenido equivocado tras AV1 | 120 o 180 | - | 0,00 % (0) | - | - | 0,00 % (0) | - | 1.000 / 1.000 |

Semilla 20261213. Filas de imagen en 1080x1350 o 2000x1500. Filas de AV1 sobre clips de 3 s en 480x270.

| Grupo | Umbral ciego | Umbral con original | Peor inocente ciego | Peor inocente con original |
|---|---|---|---|---|
| Pantalla y mensajería, sin culpable | 6,78 σ | 7,08 σ | 6,64 σ | 6,20 σ |
| Pantalla y mensajería, con culpable | 6,78 σ | 7,08 σ | 5,67 σ | 5,19 σ |
| AV1, sin culpable | 6,77 σ | 6,77 σ | 6,09 σ | 6,09 σ |
| AV1, con culpable | 6,77 σ | 6,77 σ | 5,77 σ | 5,57 σ |

Error de esquina en las filas de captura: bajo 1 % del lado corto en 99,91 a 99,98 % de las pruebas. En la fila de mitad de
tamaño es 98,11 %, bajo el 99 %.

La calidad baja de AV1 no llega a la meta. Con 0 falsas en 1.000 pruebas la tasa queda bajo 0,30 %, así que las filas de
AV1 no alcanzan para afirmar 0,1 %.

**Estado 2026-12-26: abierto.** Medición de imagen en repetición, falta velocidad. Detalle en [la nota de H5](notas/H5.md).

---

## H6. Superficie de integración y códec propio

**Objetivo:** dejar Traze usable por un cliente externo: tres capas en una pasada, CLI completa,
servicio HTTP con llaves por cliente, contenedor y benchmark completo en la CI.

**Alcance:** códec pequeño entre cuadros (compensación de movimiento por bloques más residuo DCT
cuantizado) como ataque; embebido de tres capas; CLI completa; servicio HTTP con axum (`POST
/v1/embed`, `POST /v1/detect`, `GET /salud`, `GET /metricas`), llaves por cliente con rotación
(DEC-018), límites de entrada (DEC-024), logs estructurados (DEC-021); contenedor; corrida completa
del benchmark en la CI con `--exigir-metas`; guía de uso e integración.

**Fuera:** panel web, almacenamiento de originales o de tokens, integraciones con productos concretos.

**Dependencias:** H5; E11 y E12 diseñados antes de escribir el servicio.

**Criterios de salida medibles:**
- Benchmark completo, todas las filas de H1 a H6 en su meta, la CI falla si una baja.
- `POST /v1/embed` y `POST /v1/detect` devuelven byte a byte lo mismo que la CLI sobre los mismos
  archivos.
- Un cliente no puede detectar con la llave de otro (prueba de integración y fila del benchmark).
- Imagen del contenedor bajo 50 MB y construcción reproducible (dos construcciones, mismo hash).
- Una petición de 1 GB o una imagen de 50.000 × 50.000 se rechaza en <100 ms sin reservar memoria.
- Ningún log contiene la llave ni el token en claro (prueba que captura logs y busca).

**Riesgos y mitigación:** R-19 (códec propio débil o demasiado fuerte), R-20 (tres capas se estorban),
R-21 (fuga entre clientes), R-22 (DoS por archivos).

**Entregables:** `capas`, `traze-service`, `Dockerfile`, guía de integración, CHANGELOG con 0.6.0.

| Ataque | Parámetro | Ciego: aciertos | Ciego: falsas | Ciego: margen | Informado: aciertos | Informado: falsas |
|---|---|---|---|---|---|---|
| Códec propio | calidad alta | | | | | |
| Códec propio | calidad baja | | | | | |
| Códec propio + cuadros perdidos | calidad media y 10 % | | | | | |
| Tres capas, sin ataque | - | | | | | |
| Tres capas, quitar visible y metadatos | - | | | | | |
| Tres capas, mensajería | - | | | | | |
| Llave de otro cliente | sin ataque | - | | - | - | |
| Llave rotada | detección con llave anterior registrada | | | | | |
| Detección vía HTTP | igual a CLI | | | | | |

---

## H7. Endurecimiento

**Objetivo:** que Traze aguante entradas hostiles, adversarios que conocen el algoritmo y carga
sostenida, sin regresión de resultados.

**Alcance:** modelo de amenazas escrito y revisado; fuzzing de los decodificadores de entrada y del
lector Y4M en la CI nocturna; auditoría de dependencias con cargo-deny y cargo-audit; SIMD portable y
paralelismo afinados; presupuesto de memoria; pruebas de carga del servicio; ataques de estimación
como experimento cerrado (solo medición, sin publicar removedor, DEC-002); análisis de falsos
positivos con 1 millón de archivos limpios.

**Dependencias:** H6.

**Criterios de salida medibles:**
- 0 hallazgos abiertos de severidad alta en el modelo de amenazas.
- 24 h de fuzzing acumulado por objetivo sin fallos nuevos.
- cargo-deny y cargo-audit en verde en cada PR.
- 1 millón de archivos limpios con ≤1.000 acusaciones (0,1 %) y la cola reportada.
- 12 MP en <300 ms sostenido; pico de memoria de 12 MP <4 veces el tamaño de la imagen decodificada.
- Servicio con 50 peticiones concurrentes durante 10 min sin errores ni crecimiento de memoria >10 %.
- Benchmark completo sin retroceso.

**Riesgos y mitigación:** R-23 (adversario con varias copias estima la huella), R-24 (vulnerabilidad en
una dependencia), R-22.

**Entregables:** `docs/seguridad/MODELO-DE-AMENAZAS.md`, objetivos de fuzzing, informe de carga en la
nota del hito, `deny.toml`.

| Prueba | Parámetro | Resultado | Meta |
|---|---|---|---|
| Limpios masivos | 1.000.000 archivos | ___ falsas | ≤1.000 |
| Estimación de huella (experimento cerrado) | 5 copias promediadas y restadas | ___ aciertos | documentar |
| Llave equivocada | 10.000 llaves al azar | ___ falsas | ≤10 |
| Fuzzing decodificadores | 24 h | ___ fallos | 0 |
| Fuzzing Y4M | 24 h | ___ fallos | 0 |
| Carga HTTP | 50 concurrentes, 10 min | ___ errores, p99 ___ ms | 0 errores |
| Memoria 12 MP | pico | ___ MB | <4× la imagen |

Las filas de H1 a H6 se repiten en la nota con la diferencia contra H6.

---

## H8. v1.0 pública

**Objetivo:** publicar una versión estable que otros puedan usar, auditar y citar.

**Alcance:** API de la librería congelada con semver; formato de carga y de llaves con compatibilidad
hacia atrás garantizada; documento técnico del método con la evaluación; rustdoc completo; guía de
uso y de integración; release con binarios y contenedor firmados por suma; CHANGELOG; gobernanza
(CONTRIBUTING, plantillas, protección de rama); uso responsable y límites de la prueba.

**Dependencias:** H7.

**Criterios de salida medibles:**
- `cargo doc` sin advertencias con `#![deny(missing_docs)]` en `traze-core`.
- Todas las filas del benchmark en su meta con la corrida completa de la versión 1.0.0.
- Detecciones de archivos marcados con 0.x (formatos v3 y v4) siguen funcionando (prueba dorada). El v1 y el
  v2 se retiraron antes de publicar (DEC-029).
- Binarios para Linux x86_64 y aarch64 y macOS aarch64, con sumas SHA-256 publicadas.
- Documento técnico revisado de punta a punta y reproducible con un solo comando.

**Riesgos y mitigación:** R-25 (API congelada demasiado pronto), R-26 (la marca se presenta como prueba
infalible).

**Entregables:** etiqueta v1.0.0, `docs/tecnico/METODO.md`, `docs/guias/`, `docs/legal/`,
`CONTRIBUTING.md`, `CHANGELOG.md`.

| Ataque | Parámetro | Ciego: aciertos | Ciego: falsas | Ciego: margen | Informado: aciertos | Informado: falsas |
|---|---|---|---|---|---|---|
| Todas las filas de H1 a H6 | corrida completa 1.0.0 | | | | | |
| Compatibilidad formato v3 | archivo marcado con v3 | | | | | |
| Compatibilidad formato v4 | archivo marcado con v4 | | | | | |
