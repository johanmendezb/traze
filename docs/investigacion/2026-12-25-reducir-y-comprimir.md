# Reducir y comprimir a la vez (H5)

Pregunta: cuando una copia se reduce y además pasa por JPEG, ¿qué falla primero, la geometría o la carga?

Hipótesis: el nivel de energía es suficiente y falla la búsqueda de la plantilla.

Método: `cargo run --release -p traze-bench --example prototipo_mensajeria -- 40 256` y lo mismo con 1080. 40
imágenes por escena, 240 por caso, modo ciego. La carga se mide con la geometría verdadera. La geometría se da por
hallada si una finalista de la ventana central queda a menos de un píxel del original en las cuatro esquinas.

Semilla: solo calibración.

## Resultado con el formato 3

| Caso | 256x256: carga sobre el umbral | Geometría hallada | Detecta | 1080x1080: carga | Geometría | Detecta |
|---|---|---|---|---|---|---|
| 1× JPEG 50 | 240 | 240 | 240 | 240 | 240 | 240 |
| 0,75× JPEG 75 | 240 | 192 | 239 | 240 | 145 | 240 |
| 0,75× JPEG 50 | 163 | 43 | 73 | 169 | 40 | 136 |
| 0,5× JPEG 95 | 240 | 235 | 240 | 240 | 183 | 240 |
| 0,5× JPEG 85 | 208 | 60 | 130 | 236 | 36 | 219 |
| 0,5× JPEG 75 | 93 | 27 | 39 | 161 | 15 | 93 |
| 0,5× JPEG 50 | 41 | 5 | 18 | 79 | 3 | 47 |

- **La geometría cae primero.** A 0,5× con JPEG 85 la carga todavía basta en 208 de 240 y solo se detectan 130.
- **En escenas planas y degradadas se pierden las dos.** A 0,5× con JPEG 75 la carga da 0,6 y 1,0 σ aun con la
  geometría verdadera. Un detector mejor no lo arregla.
- La causa es la zona muerta de JPEG. Un bloque plano lleva un solo coeficiente de unos 7,6. Reducido a la mitad queda
  en unos 3,8 y cae en otra frecuencia del bloque nuevo. (2,0) pasa a (4,0), con paso 12 en calidad 75, y (1,2)
  pasa a (2,4), con paso 18: se redondean a cero. (1,1) pasa a (2,2), con paso 8, y a veces sobrevive.
- La hipótesis era falsa a medias: hacía falta tocar también lo que se escribe.

## Cambios

1. **Formato 4**: el primer coeficiente de cada bloque es siempre (1,1), y también en la plantilla.
2. **Celda**: en una imagen de más de 1.400 píxeles de lado largo, cada unidad de la huella mide varios píxeles.
   Una foto de 4000x3000 reducida a 1.600 quedaba a 0,4×, fuera del rango del detector.
3. **Búsqueda de escalas sin giro** con suma coherente, cuando la magnitud no da una candidata segura.
4. **Región creciente**: si ninguna ventana de 340 px basta, las dos mejores geometrías se extienden a toda la copia y
   se reajustan en cada paso, con perspectiva.

## Resultado con el formato 4

| Caso | 256x256: carga | Geometría | Detecta | 1080x1080: carga | Geometría | Detecta |
|---|---|---|---|---|---|---|
| 1× JPEG 50 | 240 | 240 | 240 | 240 | 240 | 240 |
| 0,75× JPEG 75 | 240 | 238 | 240 | 240 | 221 | 240 |
| 0,75× JPEG 50 | 240 | 151 | 229 | 240 | 68 | 236 |
| 0,5× JPEG 95 | 240 | 239 | 240 | 240 | 213 | 240 |
| 0,5× JPEG 85 | 240 | 232 | 240 | 240 | 165 | 240 |
| 0,5× JPEG 75 | 238 | 186 | 226 | 240 | 101 | 240 |
| 0,5× JPEG 50 | 128 | 83 | 100 | 203 | 14 | 185 |

A 0,5× con JPEG 75 pasa de 39 a 226 de 240 en 256x256 (16 a 94 %) y de 93 a 240 de 240 en 1080x1080 (39 a 100 %).
Se detecta más de lo que dice la columna de geometría porque esa columna mira solo la ventana central.

**Dónde sigue fallando:** a 0,5× con JPEG 50. En 256x256 la carga solo alcanza en 128 de 240 aun con la geometría
verdadera. En 1080x1080 alcanza en 203 y se detectan 185.

## Lo que se perdió y se recuperó en el camino

La primera versión del formato 4 bajó la fila de rotación con recorte de la escena de textura: quedó entre 97,8 y 98,3 %.
La plantilla pesaba sus cuatro parejas de frecuencias como si llevaran la misma energía, y con (1,1) siempre activa ya no
era cierto. Con los pesos corregidos la fila subió a 99,67 %. Son corridas de calibración.
