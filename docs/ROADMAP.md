# Roadmap por hitos

Un hito por sesión, en el orden de PLAN.md: imagen primero, video después. Cada hito cierra con
`cargo test --workspace` en verde, su tabla de resultados llena con números reales, la diferencia
contra el hito anterior y una nota de qué falló y por qué. Si una fila no llega a su meta, el hito
cierra igual con la fila marcada y la causa escrita; la meta no se baja.

Convenciones de las tablas (detalle en [BENCHMARK.md](BENCHMARK.md)):
- **Aciertos**: pruebas donde el acusado de mayor puntaje es el comprador real (o uno de los
  coludidos en mezclas).
- **Falsas**: pruebas con al menos un inocente sobre el umbral, incluidos archivos limpios.
- **Margen**: mediana del puntaje del culpable menos el umbral, en σ.
- "-" significa que esa columna no aplica todavía en ese hito.

Las metas generales: aciertos ≥95 %, falsas ≤0,1 %, mezclas ≥80 %, PSNR ≥40 dB, SSIM ≥0,98,
12 MP en <300 ms en un núcleo.

---

## H0. Base del repositorio (E0)

**Meta medible:** `cargo build --workspace` y `cargo test --workspace` pasan en la CI; las pruebas
de `core::rng` pasan; README, decisiones, roadmap, backlog y formato de benchmark escritos.

Sin tabla de ataques.

---

## H1. Rebanada difícil en imagen: recorte, escala y JPEG, modo informado

**Entra:** generador sintético, YCbCr, DCT 8x8, máscara perceptual, espectro ensanchado con mosaico,
código corrector con decodificación suave, registro por correlación de fase, PSNR y SSIM, ataques de
recorte, escala y JPEG, primera tabla. La carga en este hito es un identificador de comprador de
10 bits con corrección (1.000 compradores); Tardos llega en H3.

**Meta medible:**
- Cada fila de la tabla con aciertos ≥95 % y falsas ≤0,1 % en modo informado.
- PSNR ≥40 dB y SSIM ≥0,98 promediados sobre todas las escenas sintéticas, y ninguna escena con
  PSNR <38 dB.
- Embebido de 12 MP en <300 ms en un núcleo (`--release`).
- Pruebas de propiedades: DCT ida y vuelta con error <1e-4; YCbCr ida y vuelta con error ≤1 nivel.

| Ataque | Parámetro | Informado: aciertos | Informado: falsas | Informado: margen | Ciego |
|---|---|---|---|---|---|
| Sin ataque | - | | | | - |
| Recorte | 10 % | | | | - |
| Recorte | 25 % | | | | - |
| Recorte | 50 % | | | | - |
| Escala | 0,5× | | | | - |
| Escala | 0,75× | | | | - |
| Escala | 1,5× | | | | - |
| Escala | 2× | | | | - |
| JPEG | calidad 95 | | | | - |
| JPEG | calidad 75 | | | | - |
| JPEG | calidad 50 | | | | - |
| Archivo limpio | sin marca | - | | - | - |

Invisibilidad: PSNR medio ___ dB, SSIM medio ___, peor escena ___. Velocidad 12 MP: ___ ms.

---

## H2. Resincronización ciega

**Entra:** FFT 2D propia, plantilla en la magnitud de la DFT, log-polar, búsqueda de escala y
rotación, traslación por autocorrelación del mosaico, rotación como ataque, recortes fuertes y
columna del modo ciego.

**Meta medible:**
- Todas las filas de H1 más las nuevas con aciertos ≥95 % y falsas ≤0,1 % en ambos modos.
- Escala estimada con error <1 % y rotación con error <0,2° en el 99 % de las pruebas sin JPEG.
- La plantilla no baja el PSNR por debajo de 40 dB.

| Ataque | Parámetro | Ciego: aciertos | Ciego: falsas | Ciego: margen | Informado: aciertos | Informado: falsas |
|---|---|---|---|---|---|---|
| Sin ataque | - | | | | | |
| Recorte | 10 / 25 / 50 % | | | | | |
| Recorte asimétrico | 50 % desde una esquina | | | | | |
| Escala | 0,5 / 0,75 / 1,5 / 2× | | | | | |
| Rotación | ±1° / ±3° / ±5° | | | | | |
| Rotación + recorte | ±5° y 25 % | | | | | |
| Escala + JPEG | 0,75× y calidad 75 | | | | | |
| JPEG | 95 / 75 / 50 | | | | | |
| Archivo limpio | sin marca | - | | - | - | |

(Cada parámetro listado con "/" es una fila propia en la tabla real.)

---

## H3. Colusión con Tardos

**Entra:** código de Tardos simétrico de ~600 bits, puntaje sobre la salida suave, calibración del
umbral con semillas separadas, ataques de mezcla de 2 y 3 copias (promedio por píxel y por regiones).
La carga pasa de identificador a palabra de Tardos.

**Meta medible:**
- Mezclas de 2 y 3 copias: ≥80 % de pruebas con un coludido real identificado.
- Falsas ≤0,1 % en todas las filas, medido con semillas distintas a las de calibración.
- Filas de copia única de H2 sin retroceso de más de 1 punto.
- Umbral calibrado escrito en la nota del hito junto al teórico de 4,75σ.

| Ataque | Parámetro | Ciego: aciertos | Ciego: falsas | Ciego: margen | Informado: aciertos | Informado: falsas |
|---|---|---|---|---|---|---|
| Copia única | sin ataque | | | | | |
| Copia única | JPEG 75 | | | | | |
| Mezcla promedio | 2 copias | | | | | |
| Mezcla promedio | 3 copias | | | | | |
| Mezcla por regiones | 2 copias | | | | | |
| Mezcla por regiones | 3 copias | | | | | |
| Mezcla + JPEG | 3 copias y calidad 75 | | | | | |
| Archivo limpio | sin marca | - | | - | - | |

---

## H4. Video

**Entra:** lector y escritor Y4M y PNG propios, generador de video sintético, reparto temporal de la
palabra, resincronización de cuadros por rasgos, cuadros perdidos, cambio de ritmo y JPEG por cuadro.

**Meta medible:**
- Filas con aciertos ≥95 % y falsas ≤0,1 % sobre clips sintéticos de 10 s.
- Marcar 1080p más rápido que el tiempo real (≥30 cuadros por segundo en un núcleo).
- Y4M ida y vuelta idéntico byte a byte.

| Ataque | Parámetro | Ciego: aciertos | Ciego: falsas | Ciego: margen | Informado: aciertos | Informado: falsas |
|---|---|---|---|---|---|---|
| Sin ataque | - | | | | | |
| Cuadros perdidos | 10 % / 30 % | | | | | |
| Cambio de ritmo | 0,8× / 1,25× | | | | | |
| JPEG por cuadro | 75 / 50 | | | | | |
| Recorte de duración | solo 3 s del clip | | | | | |
| Mezcla de copias | 3 | | | | | |
| Clip limpio | sin marca | - | | - | - | |

---

## H5. Pantalla y mensajería

**Entra:** simulador de captura de pantalla (perspectiva, moiré, gamma), perfil de app de mensajería,
quitar la marca visible y borrar metadatos, AV1 con rav1e (feature `av1`).

**Meta medible:** cada fila nueva con aciertos ≥95 % y falsas ≤0,1 % en modo ciego; las filas de H1
a H4 sin retroceso de más de 1 punto.

| Ataque | Parámetro | Ciego: aciertos | Ciego: falsas | Ciego: margen | Informado: aciertos | Informado: falsas |
|---|---|---|---|---|---|---|
| Mensajería | perfil por defecto | | | | | |
| Mensajería doble | reenviada dos veces | | | | | |
| Captura de pantalla | perspectiva leve, gamma | | | | | |
| Captura de pantalla | con moiré | | | | | |
| Quitar visible y metadatos | recorte de la banda | | | | | |
| Quitar visible y metadatos | difuminado de la banda | | | | | |
| AV1 (rav1e) | calidad media | | | | | |

---

## H6. Superficie de integración y códec propio

**Entra:** códec pequeño entre cuadros (compensación de movimiento por bloques más residuo DCT
cuantizado) como ataque, embebido de tres capas en una pasada, servicio HTTP con axum (embed y
detect, llaves por cliente), contenedor pequeño, corrida completa del benchmark en la CI con
`--exigir-metas` y documentación.

**Meta medible:**
- Benchmark completo, todas las filas de H1 a H6 en su meta, la CI falla si una baja.
- `POST /v1/embed` y `POST /v1/detect` devuelven el mismo resultado que la CLI sobre los mismos
  archivos; un cliente no puede detectar con la llave de otro.
- Imagen del contenedor bajo 50 MB.

| Ataque | Parámetro | Ciego: aciertos | Ciego: falsas | Ciego: margen | Informado: aciertos | Informado: falsas |
|---|---|---|---|---|---|---|
| Códec propio | calidad alta | | | | | |
| Códec propio | calidad baja | | | | | |
| Tres capas, sin ataque | - | | | | | |
| Tres capas, quitar visible y metadatos | - | | | | | |
| Llave de otro cliente | sin ataque | - | | - | - | |
