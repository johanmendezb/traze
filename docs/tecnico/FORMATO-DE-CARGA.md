# Formato de carga

Cómo se escribe un comprador en una copia y qué fija cada versión del algoritmo (DEC-015, DEC-016).
Código en `crates/core/src/carga.rs`, `llaves.rs`, `ecc.rs` y `acusar/mod.rs`.

## Campos

| Campo | Tamaño | Dónde viaja |
|---|---|---|
| Versión del algoritmo | 16 bits | ligada a la derivación |
| Identificador de llave | 8 bits, 0 a 255 | ligado a la derivación |
| Identificador de contenido | 32 bytes, SHA-256 de los bytes del archivo original | ligado a la derivación |
| Índice del comprador | 10 bits, 0 a 1.023 | en el código corrector (versiones 1 y 2) o como elección de la palabra de Tardos (versiones 3 y 4) |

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
- La plantilla se deriva con la versión 2 también en la 3: es la misma en las dos. La versión 4 tiene la suya.
- La palabra de Tardos se deriva con la versión 3 también en la 4.
- Todos los campos tienen largo fijo o el largo por delante, así que dos entradas distintas no pueden
  dar el mismo mensaje. Una prueba congela el formato.
- Los 32 bytes de salida siembran el estado completo de xoshiro256**. Hay una sola derivación por
  imagen y propósito.

## Umbral

Cada detección prueba `H` hipótesis:

- Informada: `H = llaves x (4 versiones x 4.096 + 3 versiones x 800)`. 4.096 es el tope de geometrías contra el
  original y 800 las que propone la plantilla.
- Ciega: `H = llaves x contenidos x 3 versiones x 800`. Son 12 ventanas (5 en la copia entera, 5 en la mitad, 1 en el
  cuarto y 1 en el octavo) con 4 geometrías finalistas cada una, más 2 geometrías extendidas a toda la copia, por 16
  posiciones del mosaico: `(12 x 4 + 2) x 16`.

El umbral es

```text
t = sqrt(2 ln(1.024 H / 2,5e-4))
```

Con una llave son 7,08 σ en modo informado y 6,78 σ en ciego con un contenido (7,43 σ con 100). Deja en 2,5e-4 la cota de acusar a alguien en una copia sin huella, cuatro
veces menos que la meta. La cota sale de la desigualdad de Hoeffding y vale con cualquier ruido,
siempre que los signos de la huella no dependan de la imagen. En modo ciego pide además que la geometría
se elija solo con la plantilla, cuyos signos son independientes de los de la carga.

La perspectiva no agrega hipótesis: cada finalista sale con una sola geometría, plana o con perspectiva. Las versiones 1
a 3 no usan las ventanas chicas ni la extensión, y aun así se cuentan.

Eso vale para las versiones 1 y 2. En la 3 y la 4 la garantía no depende de los signos ni de cómo se eligió la
geometría: la palabra de un inocente es independiente de lo que se mide, también en una mezcla. Al buscar un
segundo y un tercer coludido se cuentan ocho veces más hipótesis y se suma, como mucho, otro 2,5e-4.

## Registro de versiones

| Versión | Hito | Banda | Mosaico | Código | Plantilla |
|---|---|---|---|---|---|
| 1 | H1 | 12 frecuencias, `2 <= u + v <= 5`, `u, v <= 3` | 32x32 bloques de 8x8 | [512, 10, 240] | no tiene |
| 2 | H2 | la misma, con las frecuencias activas anidadas por bloque | el mismo | el mismo | 1 de cada 4 bloques, tesela de 64 px |
| 3 | H3 | la de la 2 | el mismo | Tardos simétrico, 600 posiciones | la de la 2 |
| 4 | H5 | la misma, y la primera de cada bloque siempre es (1,1) | el mismo, en celdas de 1 o más píxeles | el de la 3 | igual a la de la 2, con signos y frecuencias propios |

### Qué cambia en la versión 4

- **Orden de las frecuencias.** Un bloque activa primero (1,1), después (2,0) y (0,2), luego (1,2) y (2,1), y al final las
  demás. Las parejas se turnan entre bloques vecinos. Al reducir a la mitad, (1,1) pasa a (2,2), que JPEG cuantiza
  con un paso menor que las otras.
- **Amplitud.** El mínimo por bloque sube de 0,95 a 1,08 píxeles y el mínimo por coeficiente de 7,5 a 9,0. El tope de error
  no cambia: 41,5 dB por imagen.
- **Celda.** `celda = min(ceil(largo / 1.400), corto / 256)`, con mínimo 1. La huella se calcula sobre la imagen reducida
  por ese factor y se agranda. Una foto de 4000x3000 usa celdas de 3 píxeles. El detector ciego no necesita conocer
  la celda: es una escala más.

## Palabra de Tardos (versiones 3 y 4)

```text
S    = derivación con el propósito traze/tardos
prob = xoshiro256**(HMAC(S, "probabilidades"))
x_j  = xoshiro256**(HMAC(S, "palabra" | índice j u16 LE))
```

- Cada probabilidad es `sen²(φ)`, con `φ` uniforme entre `asin(√0,3)` y `asin(√0,7)`, redondeada a
  1/65.536.
- Cada salida de 64 bits de `x_j` decide cuatro posiciones, de la parte baja a la alta: la posición vale +1 si
  sus 16 bits quedan por debajo de la probabilidad, y -1 si no.
- No se guarda nada por comprador. Una prueba dorada fija las 1.024 palabras.

## Mezclas de versiones anteriores

El código corrector es de una sola copia. Tres copias promediadas y comprimidas pueden parecerse por igual a
un cuarto comprador que no participó. Con tres o más palabras sobre 5 σ el detector responde "mezcla ambigua" y
no acusa a nadie.

## Plantilla (versiones 2 a 4)

- Cada grupo de 2x2 bloques reserva uno para la plantilla. Cuál y con qué signos lo decide la semilla del
  propósito `traze/plantilla`.
- Esa semilla se deriva con el contenido en ceros. El detector ciego tiene que encontrarla antes de saber
  qué archivo es.
- El dibujo se repite cada 8x8 bloques (64 px). La carga usa los otros tres bloques de cada grupo.
- Una copia de versión 1 no la tiene: solo se detecta con el original.

Una versión publicada no se edita. Un cambio en cualquiera de estas columnas, en la máscara o en el
mensaje de derivación pide un número nuevo.

## Video

Cada cuadro de un clip lleva la versión 4 completa, igual que una imagen. El contenido es el identificador del clip.
En Y4M se marca el plano Y: la huella se escala al rango del archivo (219/255 en rango limitado). U y V no cambian.

## Lo que la plataforma tiene que guardar

El archivo original, byte a byte. Para el modo ciego basta su identificador, que `traze embed` imprime.
El identificador de contenido sale de esos bytes: si la plataforma
vuelve a codificar el original, la huella deja de encontrarse. Se eligió el archivo y no los píxeles
porque un cambio de redondeo en un decodificador alteraría los píxeles sin que nadie lo note.
