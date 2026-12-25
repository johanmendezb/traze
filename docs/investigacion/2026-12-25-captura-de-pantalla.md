# Foto de una pantalla, simulada (H5, E8-T013)

Pregunta: ¿el simulador de captura es creíble, o es tan fácil o tan duro que no dice nada?

Método: `cargo run --release -p traze-bench --example prototipo_captura -- 60`. Imagen de 1080x1350, 60 fotos por
caso y modo ciego. El caso base es 10° de inclinación, moiré, desenfoque de 0,4 píxeles y ruido 1×. Cada fila mueve un
parámetro. Solo semilla de calibración.

## El modelo

| Paso | Qué hace | Valor | De dónde sale |
|---|---|---|---|
| Pantalla | luz lineal con la curva de sRGB y rejilla de subpíxeles | franjas de un tercio de píxel y filas de cuatro quintos | IEC 61966-2-1. La forma de la rejilla es una suposición sobre un LCD de franjas |
| Moiré | el primer armónico de la rejilla, atenuado por el lente y por el área de cada píxel del sensor | amplitud 1,654 y 0,468 antes de atenuar | serie de Fourier de esas franjas. El efecto es el de Amidror, *The Theory of the Moiré Phenomenon* |
| Cámara | proyección estenopeica centrada, con la pantalla girada en una dirección al azar | 1 a 1,5 lados largos de distancia y giro de ±2° | Hartley y Zisserman, *Multiple View Geometry*. Las distancias son una elección |
| Escala | píxeles de la foto por píxel de la imagen | 1,0 a 1,8 | elección: una cámara de 12 MP que encuadra la imagen da más de 2 |
| Desenfoque | gaussiano | 0,25 píxeles de base y 0,4 a 1,2 en las filas | elección, con el barrido de abajo |
| Ruido | Poisson más gaussiano, varianza `2e-4 v + 4e-6` en luz lineal | 1× a 8× | forma de Foi y otros, IEEE TIP 17(10), 2008. Los valores son una elección |
| Revelado | exposición y curva gamma | 0,8 a 1,1 y 0,85 a 1,2 | elección |

StegaStamp (Tancik y otros, CVPR 2020) y Fang y otros (IEEE TIFS 14(6), 2019) modelan los mismos pasos. No se copiaron
valores de ahí.

No simula el mosaico de color del sensor, la distorsión del lente, el enfoque desigual, los reflejos con forma ni el
parpadeo de la pantalla. **No reemplaza fotos reales** (R-17).

![Dos fotos simuladas](2026-12-25-captura.png)

A la izquierda, 5° sin moiré. A la derecha, 15° con moiré. Cada una con un detalle a tamaño real.

## Dónde se rompe

| Caso | Detecta de 60 | Margen mediano, σ | Margen mínimo, σ |
|---|---|---|---|
| inclinación 0° | 60/60 | 14.2 | 12.9 |
| inclinación 5° | 60/60 | 14.2 | 12.9 |
| inclinación 15° | 60/60 | 14.3 | 13.0 |
| inclinación 25° | 58/60 | 14.1 | -1.9 |
| inclinación 35° | 51/60 | 13.8 | -2.2 |
| inclinación 45° | 22/60 | -1.8 | -2.3 |
| desenfoque 0 px | 60/60 | 14.1 | 13.1 |
| desenfoque 1.2 px | 60/60 | 13.7 | 1.1 |
| desenfoque 2 px | 60/60 | 11.8 | 0.6 |
| desenfoque 2.5 px | 60/60 | 9.9 | 0.3 |
| desenfoque 3 px | 55/60 | 6.9 | -2.0 |
| desenfoque 4 px | 31/60 | 0.2 | -2.3 |
| ruido 8x | 60/60 | 13.6 | 10.5 |
| ruido 32x | 59/60 | 12.1 | -2.0 |
| ruido 128x | 45/60 | 3.7 | -2.2 |
| ruido 512x | 10/60 | -1.8 | -2.2 |
| base y mensajería a 1600, calidad 75 | 60/60 | 13.1 | 9.9 |
| base y mensajería a 1280, calidad 75 | 60/60 | 12.2 | 6.1 |
| base y mensajería a 1280, calidad 50 | 59/60 | 5.5 | -0.2 |
| base y mensajería a 960, calidad 75 | 60/60 | 8.1 | 1.8 |
| base y mensajería a 800, calidad 75 | 53/60 | 4.0 | -2.2 |

- No es trivial: con más de 25° o 3 píxeles de desenfoque deja de leerse, y a 45° queda en 22 de 60.
- No es imposible: las filas de la tabla quedan dentro del rango que se lee. La más dura combina 10°, moiré y mensajería.
- El margen de las filas (12 a 14 σ) viene de la escala. Una foto a 1,0 a 1,8 píxeles por píxel conserva las frecuencias
  de la huella. Al reducirla a 800 baja a 4 σ. Una foto tomada de lejos es ese caso.

## Geometría de la foto entera

La detección para en la primera ventana de 340 píxeles que basta. Extrapolar esa geometría a la foto entera dejaba un
error de esquina de 1,9 a 8,8 % del lado corto (p99 de 100 fotos por fila). Ahora `imagen::geometria_completa` la
extiende por toda la copia después de acusar, sin cambiar a quién se acusa, y el p99 queda entre 0,03 y 0,08 %.

Un error tan chico es sospechoso. Se comprobó así: la verdad sale de la cámara simulada y el detector no la recibe, y la
prueba `la_verdad_coincide_con_la_foto` compara esa transformación con los píxeles. La plantilla cubre toda la imagen,
así que 0,03 % de 1.080 son 0,3 píxeles promediados sobre miles de bloques.

Decisión: se usan 5° y 15° con moiré, desenfoque y ruido por separado, y una fila que junta 10°, moiré y mensajería.
