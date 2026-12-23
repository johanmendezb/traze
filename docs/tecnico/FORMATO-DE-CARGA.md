# Formato de carga

Cómo se escribe un comprador en una copia y qué fija cada versión del algoritmo (DEC-015, DEC-016).
Código en `crates/core/src/carga.rs`, `llaves.rs` y `ecc.rs`.

## Campos

| Campo | Tamaño | Dónde viaja |
|---|---|---|
| Versión del algoritmo | 16 bits | ligada a la derivación |
| Identificador de llave | 8 bits, 0 a 255 | ligado a la derivación |
| Identificador de contenido | 32 bytes, SHA-256 de los bytes del archivo original | ligado a la derivación |
| Índice del comprador | 10 bits, 0 a 1.023 | en el código corrector |

Solo el índice gasta bits. Los otros tres entran en el mensaje de HMAC-SHA256 del que sale la semilla
del ensanchado. Si uno cambia, la huella es otra y la correlación con la anterior es ruido. El
detector no lee la versión ni la llave: prueba cada combinación que conoce y la que acusa dice cuáles
eran.

## Por qué no van como bits

- Meter 16 u 8 bits más en 512 posiciones baja la distancia del código y quita margen a la copia
  recortada. Como hipótesis cuestan muy poco: doblar las llaves sube el umbral unas 0,1 σ.
- Una cabecera leída con error haría descartar una detección buena.
- El identificador de llave no es secreto, pero así tampoco queda expuesto en el archivo.

El costo es tiempo: cada llave adicional repite la correlación. El registro se hace una sola vez.

## Mensaje de derivación

```text
largo(dominio) u8 | dominio | versión u16 LE | id de llave u8 | contenido 32 bytes |
largo(propósito) u8 | propósito
```

- Dominio: `traze/derivacion`.
- Propósitos: `traze/espectro`, `traze/plantilla` (H2, con el contenido en ceros) y `traze/tardos` (H3).
- Todos los campos tienen largo fijo o el largo por delante, así que dos entradas distintas no pueden
  dar el mismo mensaje. Una prueba congela el formato.
- Los 32 bytes de salida siembran el estado completo de xoshiro256**. Hay una sola derivación por
  imagen y propósito.

## Umbral

Cada detección prueba `H` hipótesis:

- Informada: `H = llaves x (2 versiones x 4.096 + 640)`. 4.096 es el tope de geometrías contra el
  original y 640 las que propone la plantilla.
- Ciega: `H = llaves x contenidos x 640`. Las 640 son 5 ventanas, 2 octavas, 4 geometrías finalistas y 16
  posiciones del mosaico.

El umbral es

```text
t = sqrt(2 ln(1.024 H / 2,5e-4))
```

Con una llave son 6,97 σ en modo informado y 6,59 σ en ciego con un contenido (7,25 σ con 100). Deja en 2,5e-4 la cota de acusar a alguien en una copia sin huella, cuatro
veces menos que la meta. La cota sale de la desigualdad de Hoeffding y vale con cualquier ruido,
siempre que los signos de la huella no dependan de la imagen. En modo ciego pide además que la geometría
se elija solo con la plantilla, cuyos signos son independientes de los de la carga.

## Registro de versiones

| Versión | Hito | Banda | Mosaico | Código | Plantilla |
|---|---|---|---|---|---|
| 1 | H1 | 12 frecuencias, `2 <= u + v <= 5`, `u, v <= 3` | 32x32 bloques de 8x8 | [512, 10, 240] | no tiene |
| 2 | H2 | la misma, con las frecuencias activas anidadas por bloque | el mismo | el mismo | 1 de cada 4 bloques, tesela de 64 px |

## Plantilla (versión 2)

- Cada grupo de 2x2 bloques reserva uno para la plantilla. Cuál y con qué signos lo decide la semilla del
  propósito `traze/plantilla`.
- Esa semilla se deriva con el contenido en ceros. El detector ciego tiene que encontrarla antes de saber
  qué archivo es.
- El dibujo se repite cada 8x8 bloques (64 px). La carga usa los otros tres bloques de cada grupo.
- Una copia de versión 1 no la tiene: solo se detecta con el original.

Una versión publicada no se edita. Un cambio en cualquiera de estas columnas, en la máscara o en el
mensaje de derivación pide un número nuevo.

## Lo que la plataforma tiene que guardar

El archivo original, byte a byte. Para el modo ciego basta su identificador, que `traze embed` imprime.
El identificador de contenido sale de esos bytes: si la plataforma
vuelve a codificar el original, la huella deja de encontrarse. Se eligió el archivo y no los píxeles
porque un cambio de redondeo en un decodificador alteraría los píxeles sin que nadie lo note.
