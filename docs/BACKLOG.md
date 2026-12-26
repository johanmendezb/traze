# Backlog por épicas

Cada épica tiene objetivo, qué entra, qué no entra, historias (`Ex-Hnn`) y tareas (`Ex-Tnnn`). Cada
tarea lleva tamaño (S: horas, M: una sesión, L: más de una sesión), dependencia si la hay y un
criterio de terminado verificable. Una tarea se marca `[x]` solo cuando cumple
[DEFINICION-DE-TERMINADO.md](DEFINICION-DE-TERMINADO.md). El hito de cada historia está en
[ROADMAP.md](ROADMAP.md); los riesgos citados (R-nn) en [RIESGOS.md](RIESGOS.md).

Formato de una tarea:
`- [ ] ID (tamaño) qué se hace. Dep: ID. Hecho: cómo se verifica.`

## Índice

| Épica | Nombre | Hitos | Tipo |
|---|---|---|---|
| E0 | Base del repositorio | H0 | producto |
| E1 | Embebedor | H1, H2, H3, H6 | producto |
| E2 | Detector y acusación | H1, H2, H3 | producto |
| E3 | Ataques | H1 a H6 | producto |
| E4 | Benchmark y medios sintéticos | H1 en adelante | producto |
| E5 | CLI | H1, H6 | producto |
| E6 | Servicio HTTP | H6 | producto |
| E7 | Video | H4, H5, H6 | producto |
| E8 | Investigación y prototipos numéricos | H1 a H5 | transversal |
| E9 | Calidad y pruebas | todos | transversal |
| E10 | Rendimiento | H1, H4, H7 | transversal |
| E11 | Seguridad | H3, H6, H7 | transversal |
| E12 | API y versionado | H1, H6, H8 | transversal |
| E13 | Observabilidad del servicio | H6, H7 | transversal |
| E14 | Empaquetado y despliegue | H6, H7, H8 | transversal |
| E15 | Documentación | todos, cierre en H8 | transversal |
| E16 | Legal y ética | H5, H8 | transversal |
| E17 | Gobernanza del repositorio | H7, H8 | transversal |

---

## E0. Base del repositorio (H0)

**Objetivo:** repositorio que compila, con reglas, documentos y CI.
**Entra:** workspace, esqueleto, documentos, rng, CI, toolchain, primer commit.
**No entra:** lógica de marca, medios, benchmark corriendo.

### E0-H01. Repositorio base
- [x] E0-T001 (M) Workspace con seis crates y esqueleto de tipos y firmas. Hecho: `cargo build --workspace` en verde.
- [x] E0-T002 (S) Licencia MIT, README, decisiones, roadmap, backlog y formato del benchmark. Hecho: archivos en el commit 1ed17e4.
- [x] E0-T003 (S) `core::rng` con xoshiro256** propio y pruebas. Hecho: `cargo test -p traze-core rng` en verde.
- [x] E0-T004 (S) CI de GitHub Actions con fmt, clippy y test. Hecho: flujo verde en el primer commit.
- [x] E0-T005 (S) Toolchain de Rust instalado y primera compilación verde (cargo 1.100.1, 2026-12-23). Hecho: `cargo --version`.
- [x] E0-T006 (S) Primer commit y repositorio público con el nombre Traze. Hecho: commit 1ed17e4.

### E0-H02. Higiene inicial pendiente
- [ ] E0-T007 (S) Fijar el toolchain en `rust-toolchain.toml` con la versión usada. Hecho: la CI lee el archivo y usa esa versión.
- [ ] E0-T008 (S) Agregar `[workspace.lints]` con `unsafe_code = "deny"` salvo en el módulo SIMD (DEC-019) y `clippy::pedantic` en advertencia revisada. Hecho: `cargo clippy --workspace -- -D warnings` en verde.
- [ ] E0-T009 (S) Caché de compilación en la CI con la acción oficial de caché de GitHub. Dep: E0-T004. Hecho: segunda corrida de la CI al menos 40 % más rápida, anotado en ESTADO.

---

## E1. Embebedor (H1, H2, H3, H6)

**Objetivo:** producir por cada comprador una copia con huella invisible que cumple PSNR ≥40 dB, SSIM
≥0,98 y 12 MP en <300 ms.
**Entra:** color, DCT, máscara, espectro ensanchado, código corrector, derivación de semillas, plantilla
de Fourier, palabra de Tardos como carga, tres capas, formato de carga versionado.
**No entra:** marcar Cb y Cr, ondículas, aprendizaje automático, HEIC.

### E1-H01. Espacio de color (H1)
- [x] E1-T001 (S) `core::color`: RGB a YCbCr BT.601 de rango completo y vuelta, en f32. Hecho: propiedad `ida_vuelta_rgb` con error ≤1 nivel en 10.000 píxeles al azar.
- [x] E1-T002 (S) Conversión de planos enteros a `Plano<f32>` y vuelta con redondeo y saturación. Dep: E1-T001. Hecho: prueba con valores 0 y 255 sin desborde.
- [ ] E1-T003 (S) Manejo del canal alfa: se conserva intacto. Hecho: prueba PNG RGBA donde el alfa sale idéntico byte a byte.

### E1-H02. DCT 8x8 (H1)
- [x] E1-T004 (M) `core::dct`: DCT-II 8x8 ortonormal y su inversa, separable por filas y columnas. Hecho: propiedad ida y vuelta con error <1e-4 en 10.000 bloques.
- [x] E1-T005 (S) Prueba contra la definición directa O(n⁴) en 1.000 bloques. Dep: E1-T004. Hecho: diferencia <1e-5.
- [x] E1-T006 (S) Propiedad de Parseval: energía igual antes y después. Dep: E1-T004. Hecho: error relativo <1e-5.
- [ ] E1-T007 (M) Recorrido de bloques de una imagen con bordes no múltiplos de 8 (relleno por espejo). Dep: E1-T004. Hecho: imagen 1001×777 ida y vuelta con error <1e-4 y mismas dimensiones.
- [ ] E1-T008 (S) Tabla de posiciones de frecuencia media elegidas, fijada por constante y documentada. Dep: E8-T004. Hecho: constante con rustdoc que cita la bitácora.

### E1-H03. Máscara perceptual (H1)
- [x] E1-T009 (M) `core::mascara`: amplitud por bloque según varianza AC (textura) y luminancia media. Dep: E8-T003. Hecho: amplitud en bloque plano < amplitud en bloque texturado, prueba con bloques sintéticos.
- [ ] E1-T010 (S) Piso y techo de amplitud configurables por constante. Dep: E1-T009. Hecho: prueba de que ningún coeficiente supera el techo.
- [x] E1-T011 (S) Atenuación en zonas casi planas para no dejar patrón visible (R-02). Dep: E1-T009. Hecho: escena plana con PSNR ≥42 dB.
- [ ] E1-T012 (S) Suavizado de la máscara entre bloques vecinos para evitar bordes de bloque. Dep: E1-T009. Hecho: diferencia media de amplitud entre vecinos <20 % en escena de degradado.

### E1-H04. Espectro ensanchado y mosaico (H1)
- [ ] E1-T013 (M) `core::espectro`: secuencia ±1 por bit sembrada por la llave, repartida sobre los coeficientes de frecuencia media. Dep: E1-T008, E11-T004. Hecho: correlación de la secuencia consigo misma = N y con la de otro bit <3√N en 1.000 casos.
- [x] E1-T014 (M) Mosaico periódico de la carga con período configurable en bloques. Dep: E1-T013. Hecho: autocorrelación de la huella con pico en el período, prueba con imagen plana.
- [x] E1-T015 (S) Suma ponderada por la máscara: `Y' = Y + α·m·s`. Dep: E1-T009, E1-T013. Hecho: PSNR y SSIM en meta sobre las 6 escenas de synth.
- [x] E1-T016 (S) Aleatorización del orden de bits dentro del mosaico por la llave. Dep: E1-T014. Hecho: dos llaves dan órdenes distintos, prueba.

### E1-H05. Código corrector (H1)
- [x] E1-T017 (M) `core::ecc`: implementar el código elegido en E8-T005 (candidatos: convolucional con Viterbi suave o repetición más BCH). Dep: E8-T005. Hecho: decodifica sin error la palabra con 10 % de símbolos borrados y SNR del prototipo.
- [x] E1-T018 (S) Interfaz suave: entrada `&[f32]` con signo, salida bits más confianza. Dep: E1-T017. Hecho: confianza baja en palabras al azar, prueba.
- [x] E1-T019 (S) Ampliación de DEC-007 con el código elegido y la medición. Dep: E1-T017. Hecho: texto en DECISIONES.md.

### E1-H06. Carga versionada y derivación (H1)
- [x] E1-T020 (M) `core::carga`: formato de carga v1 con versión del algoritmo, identificador de llave y cuerpo (DEC-015). Dep: E12-T003. Hecho: codificar y decodificar 10.000 cargas al azar sin pérdida.
- [x] E1-T021 (S) Semillas por (llave, versión, contenido, propósito) con la derivación de E11-T004. Dep: E11-T004. Hecho: cambiar un byte de cualquiera de las entradas cambia la semilla, prueba.
- [ ] E1-T022 (S) Identificador de contenido estable ante el ataque (hash de baja resolución del original). Hecho: mismo identificador para la imagen original y su JPEG 50 en modo informado.

### E1-H07. API de embebido de imagen (H1)
- [x] E1-T023 (M) `core::imagen::embeber(img, llave, token, opciones) -> Imagen`. Dep: E1-T015, E1-T017, E1-T020. Hecho: prueba de integración embeber y detectar en las 6 escenas.
- [x] E1-T024 (S) Determinismo: misma entrada, misma salida byte a byte. Dep: E1-T023. Hecho: prueba dorada (E9-T010).
- [ ] E1-T025 (S) Errores tipados para imagen demasiado pequeña (menos de un período del mosaico). Dep: E1-T023. Hecho: imagen 16×16 devuelve `Error::ImagenPequena`.

### E1-H08. Plantilla de Fourier (H2)
- [ ] E1-T026 (M) `core::plantilla`: picos simétricos en la magnitud de la DFT en una corona de frecuencias, posiciones sembradas por la llave. Dep: E10-T010. Hecho: picos detectables con SNR >6 dB en la imagen marcada sin ataque.
- [x] E1-T027 (S) Inserción de la plantilla con máscara y presupuesto de PSNR compartido con la huella. Dep: E1-T026. Hecho: PSNR ≥40 dB con huella más plantilla.
- [ ] E1-T028 (S) Número de picos y radio de la corona fijados por E8-T008. Dep: E8-T008. Hecho: constantes con rustdoc.

### E1-H09. Palabra de Tardos como carga (H3)
- [x] E1-T029 (M) Carga v3 (la v2 es la plantilla de H2): palabra de Tardos de ~600 bits generada por comprador desde la llave. Dep: E2-T020. Hecho: 1.000 palabras distintas reproducibles desde la semilla.
- [x] E1-T030 (S) Selección del formato por versión: v1 sigue disponible para pruebas de compatibilidad. Dep: E1-T029. Hecho: prueba dorada de un archivo v1 detectado con el código de H3. Ampliado en H5: la v1 y la v2 ya no se leen (DEC-029).

### E1-H10. Tres capas en una pasada (H6)
- [x] E1-T031 (M) `core::capas`: marca visible con el texto del comprador, rasterizador de texto propio con fuente de mapa de bits incluida en el código. Hecho: el texto aparece en la banda configurada, prueba por píxeles.
- [x] E1-T032 (S) Metadatos: escribir el token opaco en un campo de texto PNG o comentario JPEG mediante el crate `image` o escritura propia del segmento. Hecho: el token se lee de vuelta del archivo. Lleva una referencia opaca en vez del token (DEC-032).
- [ ] E1-T033 (M) Orden de la pasada: visible, luego invisible, luego metadatos, con la máscara calculada sobre la imagen con visible. Dep: E1-T031, E1-T023. Hecho: fila "Tres capas, sin ataque" en meta. El orden está hecho y probado en `crates/core/tests/capas.rs`. Falta la fila del benchmark.
- [x] E1-T034 (S) Opción para desactivar cada capa. Dep: E1-T033. Hecho: prueba con las 8 combinaciones.

---

## E2. Detector y acusación (H1, H2, H3)

**Objetivo:** devolver el token del comprador con su puntaje en σ y una probabilidad acotada de acusar
a un inocente, con o sin el original.
**Entra:** modo informado, modo ciego, correlación suave, decodificación, Tardos, calibración, respuesta.
**No entra:** acusar a más de 3 coludidos con la garantía de error, buscar con llaves de otros
clientes, guardar originales.

### E2-H01. Registro informado (H1)
- [x] E2-T001 (M) `core::registro`: correlación de fase entre original y sospechoso para traslación. Dep: E10-T010 o FFT mínima de H1. Hecho: traslación recuperada exacta en 1.000 pruebas sin ataque.
- [x] E2-T002 (M) Estimación de escala informada por búsqueda en pirámide. Dep: E2-T001. Hecho: escala 0,5 a 2× recuperada con error <1 % en 99 % de las pruebas.
- [x] E2-T003 (S) Realineación del sospechoso al marco del original con el remuestreo de E3-T004. Dep: E2-T002. Hecho: PSNR entre original y realineado >30 dB tras escala 0,75×.
- [ ] E2-T004 (S) Resta del original para aislar la huella en modo informado. Dep: E2-T003. Hecho: correlación con la huella verdadera >0,9 sin ataque.

### E2-H02. Correlación suave y decodificación (H1)
- [ ] E2-T005 (M) Correlación con signo por posición de la carga, acumulando todas las repeticiones del mosaico visibles. Dep: E1-T014. Hecho: con recorte 50 % la salida suave tiene el mismo signo que la carga en >90 % de las posiciones.
- [x] E2-T006 (S) Normalización de la salida suave a varianza unitaria bajo hipótesis nula. Dep: E2-T005. Hecho: en 10.000 imágenes limpias la media es 0 ± 0,02 y la varianza 1 ± 0,05.
- [x] E2-T007 (S) Decodificación de copia única con `ecc` y comparación contra los 1.000 compradores. Dep: E1-T018. Hecho: fila "Sin ataque" con 100 % de aciertos.
- [x] E2-T008 (S) Puntaje del candidato en σ y margen sobre el umbral. Dep: E2-T007. Hecho: columna margen en la tabla de H1.

### E2-H03. Modo ciego (H2)
- [x] E2-T009 (M) Detección de la plantilla en la magnitud de la DFT con filtrado de la estructura de la escena (blanqueo). Dep: E1-T026. Hecho: picos encontrados en 99 % de las pruebas sin ataque.
- [x] E2-T010 (M) `core::logpolar`: remuestreo log-polar de la magnitud con interpolación bilineal. Dep: E10-T010. Hecho: una escala 2× aparece como traslación de ln 2 en el eje radial con error <1 muestra.
- [x] E2-T011 (M) Búsqueda de escala y rotación por correlación en log-polar con refinamiento subpíxel. Dep: E2-T010. Hecho: error de escala <1 % y rotación <0,2° en 99 % sin JPEG.
- [x] E2-T012 (S) Ambigüedad de 180° y volteo: probar las hipótesis y quedarse con la de mayor correlación. Dep: E2-T011. Hecho: fila "Volteo horizontal" en meta.
- [x] E2-T013 (M) Traslación por autocorrelación del mosaico tras deshacer escala y rotación. Dep: E2-T011. Hecho: fase del mosaico correcta en 99 % de recortes asimétricos.
- [x] E2-T014 (S) Varias hipótesis de alineación con corrección de Bonferroni en el umbral. Dep: E2-T013. Hecho: falsas en limpios ≤0,1 % con 8 hipótesis.
- [ ] E2-T015 (S) Modo automático: intentar ciego y caer a informado si hay original. Dep: E2-T014. Hecho: prueba de integración con y sin original.

### E2-H04. Tardos (H3)
- [x] E2-T016 (M) `core::acusar`: probabilidades por posición con arcoseno recortada (corte t según DEC-008). Dep: E8-T010. Hecho: histograma de 100.000 muestras con forma arcoseno, prueba de bondad de ajuste.
- [x] E2-T017 (M) Puntaje simétrico sobre la salida suave. Dep: E2-T016, E2-T006. Hecho: inocentes con media 0 y varianza 1 ± 0,05 en 10.000 pruebas.
- [x] E2-T018 (M) `acusar::calibracion`: umbral empírico con `SEMILLA_CALIBRACION`, cuantil para 1e-3 por archivo. Dep: E2-T017. Hecho: umbral escrito en la nota de H3 junto al teórico 4,75σ.
- [x] E2-T019 (S) Prueba de que la medición nunca usa semillas de calibración. Dep: E2-T018. Hecho: aserción en el bench que falla si los rangos se cruzan.
- [x] E2-T020 (S) Generador de palabras de Tardos por comprador desde la llave. Dep: E11-T004. Hecho: misma palabra para la misma (llave, contenido, comprador).
- [x] E2-T021 (S) Acusación de varios: todos los que superan el umbral, ordenados por puntaje. Dep: E2-T018. Hecho: en mezclas de 3 se devuelve la lista con puntajes.

### E2-H05. Respuesta del detector (H1, H3)
- [ ] E2-T022 (S) Tipo `Deteccion { acusados: Vec<Acusado>, modo, version_carga, alineacion }` con puntaje y margen. Hecho: serializa a JSON estable (E12-T005).
- [x] E2-T023 (S) Resultado explícito "sin marca" con el puntaje máximo observado. Hecho: prueba con archivo limpio.
- [x] E2-T024 (S) Probabilidad estimada de acusación falsa por acusado (cota de cola). Dep: E2-T018. Hecho: campo presente y ≤1e-3 para acusados sobre el umbral.

---

## E3. Ataques (H1 a H6)

**Objetivo:** degradaciones realistas, parametrizadas y con semilla, solo para medir (DEC-002).
**Entra:** los ataques de cada hito.
**No entra:** ataques que estiman y restan la huella como herramienta publicada, binario que encadene
ataques sobre archivos arbitrarios, cualquier cosa pensada para quitar marcas.

### E3-H01. Geometría y JPEG (H1)
- [x] E3-T001 (S) `attacks::recorte` por porcentaje y posición con semilla. Hecho: dimensiones resultantes correctas en 1.000 casos.
- [x] E3-T002 (S) `attacks::escala` con factor arbitrario. Dep: E3-T004. Hecho: dimensiones redondeadas correctas.
- [x] E3-T003 (M) `attacks::jpeg` con el codificador del crate `image` a calidad dada. Hecho: tamaño del archivo baja con la calidad, prueba monotónica.
- [x] E3-T004 (M) Remuestreo propio bicúbico y Lanczos-3 compartido por ataques y detector (R-11). Hecho: escalar 2× y volver da PSNR >35 dB en degradados.
- [x] E3-T005 (S) Composición de ataques como lista declarativa para el bench. Hecho: "Recorte + JPEG" corre desde la tabla.

### E3-H02. Geometría avanzada (H2)
- [x] E3-T006 (S) Rotación con remuestreo y relleno por espejo. Dep: E3-T004. Hecho: rotar +5° y −5° vuelve con PSNR >30 dB.
- [x] E3-T007 (S) Recorte asimétrico y extremo. Hecho: filas nuevas de H2 corren.
- [x] E3-T008 (S) Escala anisótropa y volteo. Hecho: filas nuevas de H2 corren.

### E3-H03. Mezclas (H3)
- [x] E3-T009 (S) Mezcla promedio de k copias por píxel. Hecho: prueba con 2 copias idénticas que da la misma imagen.
- [x] E3-T010 (M) Mezcla por regiones con particiones al azar (bloques y franjas). Hecho: cada píxel viene de una sola copia, prueba.
- [x] E3-T011 (S) Mezcla ponderada con pesos configurables. Hecho: pesos que suman 1, prueba.

### E3-H04. Video (H4)
- [x] E3-T012 (S) Cuadros perdidos al azar y en ráfaga. Hecho: número de cuadros resultante correcto.
- [x] E3-T013 (M) Cambio de ritmo por duplicación y eliminación de cuadros y por mezcla de vecinos. Hecho: 0,8× y 1,25× con la duración esperada ±1 cuadro.
- [x] E3-T014 (S) JPEG por cuadro reutilizando E3-T003. Hecho: fila corre.
- [x] E3-T015 (S) Recorte de duración y reordenamiento por escenas. Hecho: filas corren.

### E3-H05. Pantalla y mensajería (H5)
- [x] E3-T016 (M) Perfil genérico de mensajería: lado largo a 1.600 px, JPEG ~70, submuestreo 4:2:0. Hecho: fila corre; parámetros documentados sin nombrar apps. Perfil a 1.280 y a 1.600, calidad 70 y 4:2:0.
- [x] E3-T017 (L) Simulador de captura: homografía, gamma, moiré por rejilla de subpíxeles, desenfoque, ruido de sensor. Dep: E8-T013. Hecho: ejemplos en la bitácora y fila corre.
- [x] E3-T018 (S) Quitar visible (recorte o difuminado de la banda) y borrar metadatos. Dep: E1-T031. Hecho: metadatos ausentes tras el ataque, prueba. La capa visible real llega en H6: la banda se simula.
- [x] E3-T019 (M) AV1 con rav1e detrás de la feature `av1`, decodificación propia no requerida: se mide sobre el cuadro reconstruido que entrega el codificador. Hecho: `cargo test -p traze-attacks --features av1` en verde.

### E3-H06. Códec propio (H6)
- [x] E3-T020 (L) `attacks::codec`: compensación de movimiento por bloques 16×16 con búsqueda en rombo. Hecho: PSNR del predicho >25 dB en paneo sintético.
- [x] E3-T021 (M) Residuo DCT 8x8 cuantizado con escala de calidad. Dep: E3-T020. Hecho: tasa de bits estimada baja con la calidad.
- [x] E3-T022 (S) Cuadros I cada N y P entre ellos. Dep: E3-T021. Hecho: filas "Códec propio" corren. Comprobado con 100 pruebas por fila y semilla de calibración; la corrida completa queda pendiente.

---

## E4. Benchmark y medios sintéticos (H1 en adelante)

**Objetivo:** una tabla reproducible con un comando y semilla fija, que falla la CI si una fila baja.
**Entra:** `traze-synth`, `traze-bench`, formato de [BENCHMARK.md](BENCHMARK.md), comparación entre
versiones, `--exigir-metas`.
**No entra:** medios reales, comparación contra productos de terceros, gráficos interactivos.

### E4-H01. Medios sintéticos de imagen (H1)
- [x] E4-T001 (M) `synth::escena` con seis tipos: degradado, ruido 1/f, figuras con bordes, textura fina, plana, mezcla. Hecho: misma semilla, mismos bytes; prueba dorada por tipo.
- [ ] E4-T002 (S) Tamaños configurables, incluido 12 MP (4.000×3.000). Hecho: genera 12 MP en <1 s.
- [ ] E4-T003 (S) Estadística de cada escena (varianza, energía por banda) en la bitácora. Hecho: tabla en `docs/investigacion/`.

### E4-H02. Binario de benchmark (H1)
- [x] E4-T004 (M) `traze-bench`: tabla declarativa de filas (ataque, parámetro, modo, meta). Hecho: corre las filas de H1.
- [x] E4-T005 (S) Derivación de semilla por (base, ataque, parámetro, índice) según BENCHMARK.md. Hecho: agregar una fila no cambia el CSV de las demás, prueba.
- [x] E4-T006 (S) Intervalo de Wilson y regla de cumplimiento. Hecho: prueba con valores conocidos.
- [x] E4-T007 (S) Salidas CSV y Markdown en `salidas/`. Hecho: columnas exactas de BENCHMARK.md.
- [ ] E4-T008 (S) `--rapido`, `--solo`, `--exigir-metas` con código de salida distinto de 0 si falla. Hecho: prueba de integración del binario.
- [x] E4-T009 (M) Paralelismo por prueba con `std::thread` y resultados idénticos al secuencial. Dep: E10-T007. Hecho: CSV igual con 1 y 8 hilos.
- [ ] E4-T010 (S) Diferencia contra la versión anterior en la tabla Markdown. Hecho: columna delta presente.
- [x] E4-T011 (S) Medición de PSNR, SSIM y tiempos en la misma corrida. Dep: E9-T005. Hecho: líneas de invisibilidad y velocidad llenas.

### E4-H03. Medios de video y CI (H4, H6)
- [x] E4-T012 (M) `synth::video` con paneo, objetos en movimiento y cortes. Hecho: clip de 10 s a 1080p reproducible.
- [ ] E4-T013 (S) Corrida rápida en la CI de cada PR con `--exigir-metas`. Hecho: un cambio que baja una fila hace fallar la CI (prueba con rama de ensayo).
- [ ] E4-T014 (S) Corrida completa en la CI semanal y al etiquetar, con el CSV como artefacto. Hecho: artefacto descargable.
- [ ] E4-T015 (S) Regla de no retroceso de 1 punto contra el CSV de referencia del último hito (DEC-023). Hecho: falla si una fila retrocede más.

---

## E5. CLI (H1 mínima, H6 completa)

**Objetivo:** usar Traze desde la terminal sobre archivos y carpetas.
**Entra:** `embed`, `detect`, `keygen`, `inspect`; llave por archivo o variable de entorno; salida
legible y JSON.
**No entra:** llaves como argumento, conversión de MP4 o MOV, interfaz gráfica.

### E5-H01. CLI mínima (H1)
- [x] E5-T001 (S) `traze embed entrada salida --token T --llave RUTA`. Dep: E1-T023. Hecho: prueba de integración que ejecuta el binario.
- [ ] E5-T002 (S) `traze detect sospechoso --original RUTA --llave RUTA --compradores LISTA`. Dep: E2-T008. Hecho: devuelve el token correcto en la prueba.
- [x] E5-T003 (S) Lectura de la llave desde `TRAZE_LLAVE_ARCHIVO` o archivo; rechazo si los permisos son más abiertos que 0600 en Unix. Dep: E11-T008. Hecho: prueba con permisos 0644 que falla con mensaje claro.

### E5-H02. CLI completa (H6)
- [x] E5-T004 (S) `--formato json` con el esquema de E12-T005. Hecho: salida válida contra el esquema.
- [x] E5-T005 (M) Carpetas de cuadros PNG e Y4M como entrada y salida. Dep: E7-T002. Hecho: prueba con clip sintético.
- [x] E5-T006 (S) `traze keygen` que escribe una llave nueva con permisos 0600 desde la fuente de entropía del sistema. Dep: E11-T007. Hecho: archivo de 32 bytes más cabecera, permisos correctos.
- [x] E5-T007 (S) `traze inspect` que muestra versión de carga e identificador de llave sin revelar la llave. Hecho: prueba de que la salida no contiene bytes de la llave.
- [x] E5-T008 (S) Códigos de salida documentados (0 detectado, 1 sin marca, 2 error de entrada, 3 error interno). Hecho: prueba por código.
- [x] E5-T009 (S) Pruebas de integración de la CLI en `crates/cli/tests/`. Hecho: `cargo test -p traze-cli` cubre los cuatro subcomandos.

---

## E6. Servicio HTTP (H6)

**Objetivo:** capa delgada sobre `traze-core` para clientes externos.
**Entra:** axum, `POST /v1/embed`, `POST /v1/detect`, `GET /salud`, `GET /metricas`, autenticación por
cliente, límites, aislamiento, contenedor.
**No entra:** panel web, almacenamiento de originales o tokens, mapeo de token a persona,
integraciones con productos concretos.

### E6-H01. Endpoints (H6)
- [x] E6-T001 (M) `POST /v1/embed` multipart con archivo y token; devuelve el archivo marcado. Dep: E1-T033. Hecho: bytes iguales a la CLI con la misma entrada.
- [x] E6-T002 (M) `POST /v1/detect` con sospechoso, original opcional y lista de tokens candidatos. Dep: E2-T022. Hecho: JSON igual a `traze detect --formato json`. Los candidatos son contenidos y no tokens (DEC-028).
- [x] E6-T003 (S) `GET /salud` sin autenticación y sin datos internos. Hecho: responde 200 con versión.
- [x] E6-T004 (S) Errores con cuerpo JSON estable y sin trazas internas. Hecho: prueba por cada código 4xx.

### E6-H02. Clientes y llaves (H6)
- [x] E6-T005 (M) Autenticación por cliente con token de acceso comparado en tiempo constante. Dep: E11-T010. Hecho: prueba de integración con token válido, inválido y ausente.
- [x] E6-T006 (M) Almacén de llaves en archivo externo montado o variables de entorno, nunca en la imagen. Dep: E11-T009. Hecho: el contenedor arranca sin llaves y rechaza peticiones.
- [x] E6-T007 (S) Un cliente no detecta con la llave de otro. Hecho: prueba de integración y fila del benchmark. Prueba de integración hecha. Fila en `--integracion`, comprobada con 100 pruebas.
- [x] E6-T008 (S) Detección con llaves anteriores registradas tras rotación. Dep: E11-T011. Hecho: fila "Llave rotada" en meta. Prueba de integración hecha. Fila en `--integracion`, comprobada con 100 pruebas.

### E6-H03. Límites y robustez (H6)
- [x] E6-T009 (S) Límite de cuerpo configurable con rechazo temprano. Dep: E11-T013. Hecho: 1 GB rechazado en <100 ms.
- [x] E6-T010 (S) Límite de píxeles y cuadros antes de decodificar. Dep: E11-T012. Hecho: 50.000×50.000 rechazado sin reservar memoria.
- [x] E6-T011 (S) Concurrencia máxima por cliente y global con cola acotada. Hecho: petición 51 recibe 429.
- [x] E6-T012 (S) Tiempo máximo por petición. Hecho: petición lenta cortada con 503.
- [x] E6-T013 (M) Pruebas de integración HTTP en `crates/service/tests/` levantando el servidor en un puerto local. Hecho: `cargo test -p traze-service` en verde.

---

## E7. Video (H4, H5, H6)

**Objetivo:** marcar y detectar video como cuadros, más rápido que el tiempo real.
**Entra:** Y4M 4:2:0 de 8 bits y secuencias PNG con código propio, palabra completa en cada cuadro, sincronía de
cuadros, velocidad 1080p.
**No entra:** audio, MP4 o MOV, Y4M de 10 bits, HEIC.

### E7-H01. Entrada y salida (H4)
- [x] E7-T001 (M) `video::y4m`: lector en streaming de cabecera y cuadros 4:2:0 de 8 bits. Hecho: lee un archivo generado por synth y devuelve los mismos planos.
- [x] E7-T002 (S) Escritor Y4M y secuencias PNG numeradas. Dep: E7-T001. Hecho: ida y vuelta idéntica byte a byte.
- [x] E7-T003 (S) Validación de cabecera con límites (DEC-024). Dep: E11-T012. Hecho: cabecera con 10⁹ píxeles rechazada.
- [x] E7-T004 (S) Rechazo explícito de 10 bits, 4:2:2 y 4:4:4 con error tipado. Hecho: prueba por variante.

### E7-H02. Reparto temporal (H4)
- [x] E7-T005 (M) Palabra repartida en segmentos de cuadros con semilla por segmento. Dep: E1-T029. Hecho: 3 s de clip contienen la palabra completa al menos una vez. En H4 se cambió por la palabra completa en cada cuadro (DEC-014): cualquier cuadro la contiene.
- [ ] E7-T006 (S) Máscara temporal: menos amplitud en cuadros de corte o movimiento brusco. Hecho: sin parpadeo medible (diferencia de amplitud entre cuadros vecinos <10 %). H4: la máscara de imagen cambia menos de 10 % de media entre cuadros vecinos, pero algunos bloques pasan de 10 % y no hay atenuación en los cortes. Queda abierta.
- [x] E7-T007 (S) Acumulación de evidencia entre cuadros en el detector. Dep: E2-T005. Hecho: margen crece con la duración, prueba.

### E7-H03. Sincronía de cuadros (H4)
- [x] E7-T008 (M) Rasgo por cuadro (miniatura de luminancia y huella de bordes) y emparejamiento por programación dinámica contra el original. Hecho: 30 % de cuadros perdidos con emparejamiento correcto >98 %.
- [x] E7-T009 (S) Modo ciego por segmentos sin original. Dep: E7-T005. Hecho: columna ciega llena en H4.
- [x] E7-T010 (S) Manejo de cortes de escena (R-12). Hecho: fila "Reordenamiento por escenas" en meta.

### E7-H04. Velocidad (H4)
- [x] E7-T011 (M) Paralelismo por cuadro con canal acotado y orden conservado. Dep: E10-T007. Hecho: salida idéntica con 1 y N hilos. H4: va por lotes de cuadros en lugar de canal, con el mismo tope de memoria.
- [x] E7-T012 (S) Medición de cuadros por segundo 1080p en un núcleo en el bench. Hecho: ≥30 cps.

---

## E8. Investigación y prototipos numéricos (H1 a H5)

**Objetivo:** decidir parámetros con números antes de escribir el código definitivo, y dejar escrito
qué se probó y qué falló.
**Entra:** prototipos en `crates/bench/examples/` o pruebas `#[ignore]`, bitácora en
`docs/investigacion/`, una entrada por experimento (DEC-025).
**No entra:** cuadernos de otros lenguajes, medios reales, código de prototipo en el núcleo.

### E8-H01. Bitácora (H1)
- [x] E8-T001 (S) `docs/investigacion/README.md` con plantilla de entrada: pregunta, hipótesis, método, semilla, resultado, decisión. Hecho: archivo creado y enlazado desde el README.
- [x] E8-T002 (S) Convención de nombre `AAAA-MM-DD-tema.md` y regla de no borrar entradas. Dep: E8-T001. Hecho: escrita en la plantilla.

### E8-H02. Prototipos de H1
- [ ] E8-T003 (M) Máscara: comparar varianza AC, gradiente y modelo de Watson simplificado por PSNR, SSIM y supervivencia a JPEG 50. Hecho: entrada en la bitácora con tabla y elección.
- [ ] E8-T004 (M) Banda de frecuencias: supervivencia por posición DCT a JPEG 95, 75 y 50 en las 6 escenas. Hecho: mapa 8×8 de supervivencia y posiciones elegidas.
- [ ] E8-T005 (M) Código corrector: comparar repetición, BCH y convolucional con Viterbi suave a la tasa y SNR medidas en E8-T004. Hecho: curva de error por SNR y elección.
- [ ] E8-T006 (S) Período del mosaico contra recorte 50 % y escala 0,5×. Hecho: período elegido con su margen.
- [ ] E8-T007 (S) Presupuesto de PSNR: amplitud máxima que deja PSNR ≥40 dB con margen de 1 dB por escena. Hecho: α por defecto elegido.

### E8-H03. Prototipos de H2 y H3
- [ ] E8-T008 (M) Plantilla: número de picos, radio y amplitud contra JPEG 50 y escala 0,5×. Hecho: elección con tasa de detección.
- [x] E8-T009 (S) Resolución del log-polar contra error de rotación y tiempo. Hecho: tamaño elegido.
- [x] E8-T010 (M) Tardos sin imagen: simular salida suave con ruido gaussiano y medir aciertos y falsas en mezclas de 2 y 3 para longitudes 400 a 800. Hecho: curva y confirmación de ~600 bits.
- [x] E8-T011 (S) Efecto de la salida suave degradada en la normalidad del puntaje (R-08). Dep: E8-T010. Hecho: cola de inocentes medida contra la gaussiana.

### E8-H04. Prototipos de H4 y H5
- [x] E8-T012 (S) Longitud del segmento temporal contra recorte de 3 s y cuadros perdidos. Hecho: longitud elegida.
- [x] E8-T013 (M) Realismo del simulador de pantalla: comparar espectro del moiré y gamma sintéticos con modelos publicados en la literatura, sin usar capturas reales. Hecho: entrada con parámetros y referencias bibliográficas. Sin capturas reales que lo confirmen (R-17).
- [ ] E8-T014 (S) Revisión al cierre de cada hito: qué hipótesis de la bitácora resultaron falsas. Hecho: sección en la nota de cada hito.

---

## E9. Calidad y pruebas (todos)

**Objetivo:** que cada número de la tabla sea confiable y que nada se rompa en silencio.
**Entra:** unitarias, propiedades con arnés propio, regresión dorada, fuzzing propio, integración CLI y
HTTP, cobertura.
**No entra:** crates de pruebas de propiedades o fuzzing externos (DEC-017), pruebas con medios reales.

### E9-H01. Arnés de propiedades (H1)
- [x] E9-T001 (M) Módulo `core::prueba` (solo en `cfg(test)` y feature `arnes`) con generadores sobre `rng` y macro `propiedad!` que reporta la semilla que falla. Hecho: una propiedad falsa a propósito imprime la semilla y se reproduce con ella.
- [x] E9-T002 (S) Reducción simple del caso que falla (achicar tamaño y valores). Dep: E9-T001. Hecho: prueba de que reduce un vector de 1.000 a menos de 10 elementos.
- [ ] E9-T003 (S) Variable `TRAZE_CASOS` para subir el número de casos en la CI nocturna. Dep: E9-T001. Hecho: 100.000 casos en la nocturna.

### E9-H02. Unitarias de señal (H1)
- [x] E9-T004 (S) Pruebas de color, DCT y máscara listadas en E1 con el arnés. Dep: E9-T001. Hecho: `cargo test -p traze-core` en verde.
- [ ] E9-T005 (M) `core::metricas`: PSNR y SSIM propios validados contra valores calculados a mano en imágenes 8×8 conocidas. Hecho: error <1e-6 en PSNR y <1e-4 en SSIM.
- [x] E9-T006 (S) SSIM con ventana gaussiana 11×11 y constantes estándar documentadas. Dep: E9-T005. Hecho: SSIM de una imagen consigo misma = 1.

### E9-H03. Regresión dorada (H1 en adelante)
- [x] E9-T007 (M) Directorio `crates/core/tests/doradas/` con hashes SHA-256 de salidas para semillas fijas, nunca medios (DEC-020). Hecho: prueba que regenera y compara.
- [x] E9-T008 (S) Comando para actualizar los hashes a propósito con motivo en el commit. Dep: E9-T007. Hecho: `TRAZE_ACTUALIZAR_DORADAS=1` documentado.
- [x] E9-T009 (S) Doradas de synth por tipo de escena. Dep: E4-T001. Hecho: prueba en verde.
- [x] E9-T010 (S) Doradas de embebido v1, v2 y, desde H3, v3. Dep: E1-T024. Hecho: prueba en verde.
- [x] E9-T011 (S) Doradas de detección: archivos marcados con versiones anteriores se regeneran por semilla y se detectan. Dep: E12-T004. Hecho: prueba de compatibilidad en verde.

### E9-H04. Fuzzing propio (H4, H7)
- [x] E9-T012 (M) Arnés de fuzzing en `crates/fuzz-propio/` (binario fuera de la publicación) con mutador sobre `rng`: volteo de bits, bytes interesantes, truncado, repetición. Hecho: encuentra un pánico plantado a propósito en menos de 1 min.
- [x] E9-T013 (S) Objetivo: lector Y4M. Dep: E9-T012, E7-T001. Hecho: 1 millón de entradas sin pánico.
- [ ] E9-T014 (S) Objetivo: decodificación de entrada PNG, JPEG y WebP vía `image` con los límites de DEC-024. Dep: E9-T012. Hecho: 1 millón de entradas sin pánico ni memoria sobre el límite.
- [ ] E9-T015 (S) Objetivo: parser de la carga y del archivo de llave. Dep: E9-T012. Hecho: 1 millón de entradas sin pánico.
- [ ] E9-T016 (S) Objetivo: cuerpo multipart del servicio. Dep: E6-T001. Hecho: 1 millón de entradas sin pánico.
- [ ] E9-T017 (S) Corpus de semillas en el repositorio (solo bytes sintéticos pequeños) y casos que fallaron como regresión. Hecho: cada fallo encontrado queda como prueba unitaria.
- [ ] E9-T018 (S) Fuzzing nocturno en la CI con tiempo acotado por objetivo. Hecho: flujo nocturno con artefacto de fallos.

### E9-H05. Integración y cobertura (H6)
- [ ] E9-T019 (S) Prueba de punta a punta: synth, embed CLI, ataque, detect HTTP. Dep: E6-T013. Hecho: en verde en la CI. Hecha en `crates/cli/tests/servicio.rs`. Falta verla en la CI de GitHub.
- [ ] E9-T020 (S) Medición de cobertura con la instrumentación de `rustc` (`-C instrument-coverage`) y `llvm-profdata` del toolchain. Hecho: informe en la CI; `traze-core` ≥85 % de líneas. En local da 96,5 % (`docs/guias/medir-cobertura.sh`) y hay flujo `cobertura`, semanal. Falta ver el informe en la CI de GitHub.
- [x] E9-T021 (S) Pruebas de pánico: ninguna función pública de `core` entra en pánico con entradas válidas en tipo. Hecho: propiedades sobre las funciones públicas. En `crates/core/tests/panico.rs` y `json.rs`.

---

## E10. Rendimiento (H1, H4, H7)

**Objetivo:** 12 MP en <300 ms en un núcleo y 1080p en tiempo real, con memoria acotada.
**Entra:** microbenchmarks propios, perfilado, SIMD portable sin dependencias, paralelismo con la
biblioteca estándar, presupuesto de memoria.
**No entra:** GPU, crates de paralelismo o SIMD externos (DEC-019).

### E10-H01. Medición (H1)
- [ ] E10-T001 (M) Arnés de microtiempo propio en `crates/bench/src/micro.rs`: calentamiento, mediana y p95 de N repeticiones con `std::time::Instant`. Hecho: reporta DCT de 1.000 bloques con variación <5 % entre corridas.
- [ ] E10-T002 (S) Microbenchmarks de color, DCT, máscara, espectro, embebido 12 MP y detección. Dep: E10-T001. Hecho: tabla en la salida del bench.
- [ ] E10-T003 (S) Guía de perfilado con `perf` o Instruments y `cargo build --profile perfilado` con símbolos. Hecho: perfil `perfilado` en Cargo.toml (cuando se pueda tocar) y guía en `docs/guias/`.
- [x] E10-T004 (S) Presupuesto de tiempo por etapa del embebido 12 MP. Hecho: tabla en la nota de H1 que suma <300 ms.

### E10-H02. Optimización de H1
- [ ] E10-T005 (M) DCT con factorización rápida (AAN o Loeffler) en f32. Dep: E1-T004. Hecho: ≥3× más rápida que la separable directa con el mismo error.
- [x] E10-T006 (M) Fusión de pasadas: color, DCT, suma y DCT inversa por bloque sin planos intermedios. Hecho: 12 MP en <300 ms.
- [ ] E10-T007 (S) Utilidad de paralelismo por franjas con `std::thread::scope`. Hecho: salida idéntica con 1 y N hilos.

### E10-H03. FFT y SIMD (H2, H7)
- [x] E10-T010 (M) `core::fft`: radix-2 iterativa más Bluestein para tamaños arbitrarios, 2D por filas y columnas. Hecho: ida y vuelta con error relativo <1e-9; prueba contra DFT directa.
- [ ] E10-T011 (M) Camino SIMD con `std::arch` (SSE2/AVX2 y NEON) detrás de detección en tiempo de ejecución, con camino escalar de referencia. Hecho: resultado idéntico al escalar en 100.000 casos y ≥2× en DCT.
- [ ] E10-T012 (S) Bandera para forzar el camino escalar en pruebas. Dep: E10-T011. Hecho: la CI corre ambos caminos.

### E10-H04. Memoria (H7)
- [ ] E10-T013 (S) Medición de pico de memoria con un asignador contador propio en el bench. Hecho: pico reportado por fila de velocidad.
- [ ] E10-T014 (M) Procesamiento por franjas para imágenes grandes. Dep: E10-T013. Hecho: pico de 12 MP <4× la imagen decodificada.
- [ ] E10-T015 (S) Video sin cargar el clip entero: ventana de cuadros acotada. Dep: E7-T011. Hecho: memoria constante con clips de 10 s y 60 s.

---

## E11. Seguridad (H3, H6, H7)

**Objetivo:** que un adversario que conoce el algoritmo pero no la llave no pueda falsificar, quitar a
bajo costo ni incriminar, y que el servicio aguante entradas hostiles.
**Entra:** modelo de amenazas, derivación de llaves, gestión y rotación, límites de entrada, aislamiento
entre clientes, auditoría de dependencias.
**No entra:** publicar herramientas de remoción, protección contra quien tiene la llave del cliente.

### E11-H01. Modelo de amenazas (H3, H7)
- [x] E11-T001 (M) `docs/seguridad/MODELO-DE-AMENAZAS.md`: activos (llaves, tokens, originales), actores (comprador que filtra, coalición de 3, adversario que conoce el algoritmo, cliente malicioso, atacante del servicio), supuestos de Kerckhoffs. Hecho: documento revisado al cierre de H3. Escrito en H5. Se revisa en H6 y H7.
- [x] E11-T002 (S) Análisis de incriminación: probabilidad de que una coalición fabrique una copia que acuse a un inocente. Dep: E2-T018. Hecho: sección con cota y medición.
- [ ] E11-T003 (S) Revisión del modelo en H7 con cada amenaza mapeada a una prueba o a un riesgo aceptado. Dep: E11-T001. Hecho: tabla amenaza, control, prueba.

### E11-H02. Derivación criptográfica (H1)
- [x] E11-T004 (M) `core::llaves::derivar`: HMAC-SHA256 escrito a mano (DEC-016) para derivar semillas por (llave, versión, contenido, propósito). Hecho: vectores de prueba oficiales de SHA-256 (FIPS 180-4) y HMAC (RFC 4231) en verde.
- [x] E11-T005 (S) Separación de dominio por propósito con etiquetas fijas (`traze/espectro/v1`, etc.). Dep: E11-T004. Hecho: semillas distintas por propósito, prueba.
- [x] E11-T006 (S) Comparación en tiempo constante para tokens de acceso y llaves. Hecho: función propia con prueba de igualdad y desigualdad.

### E11-H03. Gestión de llaves (H6)
- [x] E11-T007 (S) Generación de llaves desde la entropía del sistema (`/dev/urandom` o `getrandom` del sistema operativo vía std) sin crates. Hecho: 1.000 llaves distintas y prueba de lectura.
- [x] E11-T008 (S) Formato del archivo de llave: cabecera con versión e identificador de llave, 32 bytes, permisos 0600. Hecho: lector rechaza versiones desconocidas.
- [x] E11-T009 (S) `LlaveCliente` sin `Debug` ni `Display` con bytes; borrado de memoria al soltar. Hecho: prueba de que `format!("{:?}")` no contiene bytes.
- [x] E11-T010 (S) Tokens de acceso del servicio guardados como hash, nunca en claro. Dep: E11-T004. Hecho: el almacén contiene solo hashes.
- [x] E11-T011 (M) Rotación: llave activa para embeber, llaves anteriores solo para detectar, elegidas por el identificador de llave de la carga (DEC-018). Hecho: archivo marcado con la llave anterior se detecta tras rotar.

### E11-H04. Entradas hostiles (H4, H6)
- [x] E11-T012 (S) Límites de DEC-024 aplicados antes de decodificar (dimensiones de la cabecera, píxeles totales, cuadros). Hecho: pruebas por límite.
- [x] E11-T013 (S) Límite de bytes de entrada y de memoria de decodificación configurado en `image`. Hecho: bomba de descompresión PNG sintética rechazada.
- [x] E11-T014 (S) Aislamiento entre clientes: ninguna caché ni estado compartido indexado sin el cliente. Dep: E6-T005. Hecho: prueba de integración con dos clientes concurrentes.

### E11-H05. Dependencias (H6, H7)
- [ ] E11-T015 (S) `deny.toml` con licencias permitidas, fuentes solo de crates.io y prohibición de duplicados innecesarios. Hecho: `cargo deny check` en verde en la CI. En verde en local. Falta verla en la CI de GitHub.
- [ ] E11-T016 (S) `cargo audit` en la CI de cada PR y semanal. Hecho: flujo verde. Lo cubre cargo-deny, con la misma base de avisos. Falta ver el flujo en GitHub.
- [x] E11-T017 (S) Lista de dependencias transitivas con su motivo en `docs/seguridad/DEPENDENCIAS.md`. Hecho: generada con `cargo tree` y revisada.
- [x] E11-T018 (S) `SECURITY.md` con cómo reportar vulnerabilidades. Hecho: archivo en la raíz.

---

## E12. API y versionado (H1, H6, H8)

**Objetivo:** poder cambiar el algoritmo sin romper detecciones viejas ni a quien usa la librería.
**Entra:** semver, MSRV, formato de carga versionado, compatibilidad de llaves, esquema JSON estable.
**No entra:** compatibilidad binaria entre versiones de Rust, API en otros lenguajes.

### E12-H01. Formato de carga (H1, H3)
- [x] E12-T001 (S) Escribir la especificación del formato de carga en `docs/tecnico/FORMATO-DE-CARGA.md`. Hecho: documento con campos, tamaños y versiones.
- [x] E12-T002 (S) Registro de versiones del algoritmo: cada versión fija parámetros (banda, período, código, plantilla). Hecho: tabla en el documento.
- [x] E12-T003 (S) Tipo `VersionAlgoritmo` con las versiones soportadas por el detector. Hecho: prueba de que una versión desconocida da error tipado.
- [x] E12-T004 (S) Detector que prueba las versiones soportadas en orden y corrige el umbral por el número de hipótesis. Dep: E2-T014. Hecho: archivo v1 detectado con el código de H3. Ampliado en H5: la v1 y la v2 ya no se leen (DEC-029).

### E12-H02. API de la librería (H6, H8)
- [x] E12-T005 (S) Esquema JSON de la respuesta de detección en `docs/tecnico/esquema-deteccion.json`. Hecho: prueba que valida la salida contra el esquema con un validador propio mínimo.
- [x] E12-T006 (S) Revisar la superficie pública de `traze-core`: lo interno pasa a `pub(crate)`. Hecho: lista de items públicos en el CHANGELOG. Lista en la sección de H6 del CHANGELOG.
- [x] E12-T007 (S) `#[non_exhaustive]` en enums y structs de opciones públicos. Hecho: clippy en verde. En verde en local con clippy.
- [ ] E12-T008 (S) MSRV declarada en `rust-version` y probada en la CI. Hecho: flujo con la MSRV en verde. Es 1.88; `cargo +1.88.0 check --workspace --locked` pasa en local y hay trabajo `msrv`. Falta verlo en la CI de GitHub.
- [x] E12-T009 (S) Política semver en `docs/tecnico/VERSIONADO.md`: qué es cambio mayor (formato de carga sin compatibilidad, API pública). Hecho: documento.
- [x] E12-T010 (S) Versionado de la API HTTP por prefijo `/v1/` y regla de deprecación. Hecho: documentado en la guía de integración.

---

## E13. Observabilidad del servicio (H6, H7)

**Objetivo:** saber qué hace el servicio sin registrar datos personales ni secretos.
**Entra:** logs estructurados, métricas, identificador de petición.
**No entra:** crates de trazas o métricas externos (DEC-021), envío a servicios de terceros.

### E13-H01. Logs y métricas
- [x] E13-T001 (M) Logger propio de líneas JSON a stderr con nivel, campo `peticion_id`, cliente por identificador y duración. Hecho: prueba que parsea la línea.
- [x] E13-T002 (S) Lista blanca de campos: nunca token, llave, nombre de archivo ni bytes. Dep: E13-T001. Hecho: prueba que captura los logs de una corrida completa y busca token y llave.
- [x] E13-T003 (M) `GET /metricas` en formato de texto de exposición estándar escrito a mano: peticiones por endpoint y código, duración por cubetas, detecciones con y sin marca. Hecho: prueba del formato.
- [x] E13-T004 (S) Identificador de petición devuelto en la cabecera `x-peticion-id`. Hecho: prueba.
- [x] E13-T005 (S) Medición por etapa (decodificar, alinear, detectar) en los logs de nivel depuración. Hecho: campos presentes. Se activa con `TRAZE_NIVEL=depuracion`; prueba en `crates/service/tests/http.rs`.
- [x] E13-T006 (S) Guía de operación con alertas sugeridas (tasa de 5xx, p99, memoria). Hecho: `docs/guias/OPERACION.md`.

---

## E14. Empaquetado y despliegue (H6, H7, H8)

**Objetivo:** entregar binarios y contenedor pequeños, reproducibles y verificables.
**Entra:** contenedor, construcción reproducible, releases con binarios, CHANGELOG.
**No entra:** publicación en registros de paquetes de sistemas operativos, orquestación concreta.

### E14-H01. Contenedor (H6)
- [x] E14-T001 (M) `Dockerfile` en dos etapas con binario estático (musl) sobre imagen mínima, usuario sin privilegios. Hecho: imagen <50 MB.
- [x] E14-T002 (S) Construcción reproducible con `SOURCE_DATE_EPOCH` y `--remap-path-prefix`. Hecho: dos construcciones dan el mismo hash del binario.
- [x] E14-T003 (S) Sistema de archivos de solo lectura y llaves por volumen. Hecho: el contenedor corre con `--read-only`.

### E14-H02. Releases (H6, H8)
- [x] E14-T004 (S) `CHANGELOG.md` con formato de secciones por versión (agregado, cambiado, corregido, seguridad). Hecho: entrada por hito desde H1.
- [ ] E14-T005 (M) Flujo de release al etiquetar: binarios Linux x86_64 y aarch64, macOS aarch64, sumas SHA-256 y tabla del benchmark adjunta. Hecho: release de prueba en una etiqueta de ensayo.
- [x] E14-T006 (S) Versión del binario con commit y fecha (`traze --version`). Hecho: prueba (`crates/cli/tests/version.rs`), también compilado fuera de git.
- [ ] E14-T007 (S) Publicación de `traze-core` en crates.io en H8 (decisión del dueño). Hecho: `cargo publish --dry-run` en verde.

---

## E15. Documentación (todos, cierre en H8)

**Objetivo:** que alguien externo use, integre, audite y reproduzca Traze sin preguntar.
**Entra:** rustdoc, guía de uso, guía de integración genérica, documento técnico del método,
documentos de estado.
**No entra:** documentación de productos concretos que integren Traze.

### E15-H01. Rustdoc
- [ ] E15-T001 (S) Rustdoc en cada módulo de `core` con el porqué y la referencia a la decisión. Hecho: `cargo doc --no-deps` sin advertencias.
- [ ] E15-T002 (S) Ejemplos ejecutables en rustdoc para `embeber` y `detectar`. Hecho: `cargo test --doc` en verde.
- [ ] E15-T003 (S) `#![deny(missing_docs)]` en `traze-core` en H8. Hecho: compila.

### E15-H02. Guías
- [ ] E15-T004 (M) `docs/guias/USO.md`: instalar, generar llave, marcar, detectar, leer el resultado. Hecho: cada comando de la guía corre en una prueba de integración.
- [ ] E15-T005 (M) `docs/guias/INTEGRACION.md`: cómo una plataforma genérica llama a la API, guarda originales y tokens, rota llaves. Hecho: ejemplo con `curl` probado contra el contenedor.
- [ ] E15-T006 (S) `docs/guias/INTERPRETAR-RESULTADOS.md`: qué significa el puntaje en σ y qué no prueba. Dep: E16-T002. Hecho: documento.

### E15-H03. Documento técnico
- [ ] E15-T007 (L) `docs/tecnico/METODO.md`: modelo, embebido, resincronización, Tardos, calibración, evaluación con las tablas y limitaciones. Hecho: cada número del documento sale del CSV de la versión citada.
- [ ] E15-T008 (S) Script en el bench que regenera las tablas del documento técnico. Dep: E15-T007. Hecho: un comando produce las tablas.
- [ ] E15-T009 (S) Referencias bibliográficas de los métodos usados (Tardos, Fourier-Mellin, espectro ensanchado). Hecho: sección de referencias.

### E15-H04. Documentos de estado
- [ ] E15-T010 (S) Nota de cierre por hito en ROADMAP con tabla, diferencia y qué falló. Hecho: presente en cada hito cerrado.
- [ ] E15-T011 (S) ESTADO.md actualizado al cerrar cada sesión. Hecho: fecha de hoy en el archivo.

---

## E16. Legal y ética (H5, H8)

**Objetivo:** dejar claro para qué sirve Traze, qué prueba y qué no, y cómo se usa con responsabilidad.
**Entra:** uso responsable, límites de la marca como prueba, política de no publicar removedores,
privacidad.
**No entra:** asesoría legal por jurisdicción.

### E16-H01. Documentos
- [ ] E16-T001 (S) `docs/legal/USO-RESPONSABLE.md`: usos previstos, usos no aceptados, consentimiento informado de compradores. Hecho: documento enlazado desde el README.
- [ ] E16-T002 (S) `docs/legal/LIMITES-DE-LA-PRUEBA.md`: la detección es evidencia probabilística con su cota de error, no prueba única; cómo reportarla. Hecho: documento citado por la respuesta de detección.
- [ ] E16-T003 (S) `docs/legal/POLITICA-DE-ATAQUES.md`: los ataques miden, no se publica removedor, cómo se tratan reportes de remoción (DEC-002). Hecho: documento.
- [ ] E16-T004 (S) `docs/legal/PRIVACIDAD.md`: el motor solo ve tokens opacos, qué guarda el servicio (nada) y qué registra. Dep: E13-T002. Hecho: documento coherente con la prueba de logs.
- [ ] E16-T005 (S) Revisión de que ningún perfil de ataque nombra productos concretos. Hecho: búsqueda en el repositorio sin coincidencias.

---

## E17. Gobernanza del repositorio (H7, H8)

**Objetivo:** que contribuir sea predecible y revisable.
**Entra:** CONTRIBUTING, plantillas, convención de commits, protección de rama, revisión.
**No entra:** comunidad, foros, patrocinio.

### E17-H01. Reglas
- [ ] E17-T001 (S) `CONTRIBUTING.md`: reglas del proyecto, cómo correr pruebas y bench, definición de terminado. Hecho: archivo en la raíz.
- [ ] E17-T002 (S) Convención de commits `tipo(ámbito): descripción` con tipos fijos. Hecho: documentada y verificada por un paso de la CI sobre los mensajes del PR.
- [ ] E17-T003 (S) Plantillas de issue (error, propuesta de ataque, pregunta) y de PR con la casilla de benchmark. Hecho: archivos en `.github/`.
- [ ] E17-T004 (S) Protección de la rama main: PR obligatorio, CI verde, historia lineal, sin forzar. Hecho: configuración aplicada (requiere al dueño).
- [ ] E17-T005 (S) `CODEOWNERS` y regla de revisión para `core`, `llaves` y `acusar`. Hecho: archivo en `.github/`.
- [ ] E17-T006 (S) Código de conducta breve. Hecho: archivo en la raíz.
