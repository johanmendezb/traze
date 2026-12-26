# Formato del benchmark

Fijado antes del primer embebedor (pendiente de PLAN.md).

## Qué cuenta y qué no

- Cada prueba se detecta en dos modos. El informado recibe la copia, el original, el identificador de
  contenido y la llave. El ciego recibe la copia, los contenidos candidatos y la llave. Ninguno recibe el
  comprador, el ataque, sus parámetros ni la semilla.
- **Margen**: mediana de puntaje menos umbral. El puntaje no puede pasar de 22,6 σ.
- El ataque de escala usa el remuestreo del crate `image` con filtro al azar (bilineal, bicúbico o
  Lanczos-3), no el del detector. La rotación usa uno propio de `traze-attacks`, también con filtro al
  azar (bilineal, Mitchell o Lanczos-3).
- La fila de geometría continua sortea escala (0,5 a 2×) y giro (±5°) sin redondear. Los valores redondos
  de las otras filas podrían coincidir con la rejilla de búsqueda.
- Filas sin culpable: archivo limpio, limpio con la plantilla de otra llave, llave de otro cliente,
  contenido equivocado, 100 contenidos equivocados y registro forzado a fallar. Toda acusación en ellas
  es falsa, salvo en la de registro forzado, sola o sobre una mezcla: la copia sí lleva huella, y si la geometría al azar cae cerca de la verdadera, acusar a su
  comprador es correcto. Ahí cuenta como falsa acusar a cualquier otro.
- **Error de geometría**: p99 de escala y rotación en modo ciego sobre todas las pruebas sin JPEG,
  contando también las que fallan.
- La fila "Archivo limpio, sin marca" sortea un ataque que cambie los píxeles. Sin ataque o con solo
  recorte, un archivo limpio es idéntico al original y no acusar es trivial.

- **Mezclas**: cada copia es del mismo archivo y de un comprador distinto. "Acierto" es acusar al menos a un
  coludido real y a ningún inocente. Aparte se informa a cuántos coludidos se identifica. La meta es 80 %.
- La mezcla por regiones sortea franjas o rectángulos de distinto tamaño, con partes iguales por copia: es el
  reparto que menos evidencia deja.
- En "3 limpios mezclados" cada copia limpia pasa antes por JPEG con calidad de 50 a 95. Tres limpios
  idénticos darían el original.
- **Umbral empírico**: con el inocente más alto de cada detección completa, el valor que deja una acusación
  falsa por cada mil archivos. Solo calibra si la corrida usa `--calibracion`.

## Semillas

- `SEMILLA_BASE = 20261213`: de ella se derivan escenas, compradores, ataques y llaves de prueba de
  la medición. Publicada; cualquiera reproduce la tabla.
- `SEMILLA_CALIBRACION = 0xCA11B00000000000`: rango propio para calibrar umbrales. Nunca se mide con
  ella (DEC-009).
- La semilla de cada prueba es una derivación de (semilla base, ataque, parámetro, índice de prueba),
  de modo que agregar un ataque no cambia los resultados de los demás.

## Tamaño

- Corrida completa: 10.000 pruebas por fila, 1.000 compradores por archivo.
- Corrida rápida (`--rapido`, para la CI de cada commit): 200 pruebas por fila con las mismas
  semillas; la completa corre al cerrar cada hito. Eran 1.000 en H1. Con dos modos y 48 filas,
  1.000 no caben en 10 minutos en el equipo de GitHub. Las filas sin culpable usan 40: son las más
  lentas, y ni con 200 demuestran un 0,1 %. Siete filas que otra más dura cubre se saltan: recorte de 10 y
  25 %, JPEG 95 y 85, recorte de 25 % con JPEG, 100 candidatos sin ataque y escena plana sin ataque.
- Si la tasa de una fila de la corrida rápida llega a la meta pero su intervalo no decide, y no hay
  falsas, la fila se mide de nuevo con 1.000 pruebas y se juzga con la misma meta. Hace falta porque una
  fila de 99 % falla 4 o más de 200 una de cada siete veces. La corrida completa no amplía nada.

- Tamaños reales (`--tamanos`): 1080x1350 con 2.000 pruebas por fila y 4000x3000 con 120. Va aparte
  porque no alcanza para afirmar 0,1 % de falsas por fila.
- `--pruebas N` cambia el número de pruebas por fila y `--hilos N` el de hilos.
- `--parte 1/2` corre la mitad de las filas de imagen. La CI usa dos máquinas.
- `--calibracion` usa la semilla de calibración, para ajustar parámetros sin mirar la medición.

## Video

`--video` corre las filas de video, aparte de las de imagen.

- Clips sintéticos de 10 s a 30 cuadros por segundo y 480x270, con tres cortes. Tienen paneo o cámara fija (una de
  cada tres tomas), objetos que se mueven y grano distinto en cada cuadro.
- Pruebas por fila: 10.000 a ciegas, 3.000 con el original y 3.000 en las filas sin culpable. Con 0 falsas en
  3.000, la tasa queda bajo 0,1 % con 95 % de confianza. La regla general de 10.000 por fila solo se cumple a
  ciegas y con culpable.
- El clip no se guarda entero: cada cuadro se genera, marca y ataca cuando el detector lo pide.
- El JPEG por cuadro comprime el plano Y tal como está en el archivo, en rango limitado. No pasa por color.
- El recorte y la escala son iguales en todos los cuadros.
- Mezcla por tramos: cada tramo de 1 a 30 cuadros sale de una copia distinta.
- El modo informado recurre al ciego si comparar con el original no basta. La tabla de sincronía dice en cuántas
  pruebas no hizo falta.
- Sincronía: un cuadro cuenta como bien emparejado si se le asigna el suyo o un vecino inmediato.
- Cola de inocentes: el puntaje acumulado de unos pocos clips con miles de llaves al azar. Prueba que, dado un clip,
  el puntaje de un inocente está bien normalizado y su cola no pesa de más. No prueba qué pasa con otros
  contenidos ni incluye la búsqueda de geometría. De eso se encargan las filas sin culpable.
- Grupo de 1080p: 80 pruebas por fila y 40 sin culpable. No demuestra un 0,1 %.
- Corrida rápida: 100 pruebas a ciegas, 75 con el original y 10 sin culpable, sin las seis filas que otra más dura
  cubre.
- `--video --limites` mide casos fuera de la tabla.

## Columnas por fila

`ataque, parametro, modo, pruebas, aciertos_pct, falsas_pct, margen_sigma_mediana,
intervalo_95_aciertos, meta_aciertos, meta_falsas, cumple, identificados, todos_pct, peor_inocente`

El intervalo del 95 % es el de Wilson. Una fila cumple si el límite inferior del intervalo de
aciertos llega a la meta y la tasa de falsas está en o bajo la meta (con 10.000 pruebas, ≤10 casos).

## Salidas

- `salidas/bench-<version>.csv` con todas las filas.
- `salidas/bench-<version>.md` con la tabla legible, coludidos identificados, umbral empírico,
  invisibilidad, puntaje e histograma de inocentes, y tiempos.
- `salidas/bench-<version>-tamanos.md` y un CSV por tamaño.
- `salidas/bench-video-<version>.md` y sus CSV, con sincronía, parpadeo, cola de inocentes y cuadros por segundo.
- `salidas/` está fuera del repositorio; la tabla de cada hito se copia a `docs/ROADMAP.md`.

## Comando

```
cargo run --release -p traze-bench -- --semilla 20261213 [--rapido] [--exigir-metas] [--solo <ataque>] [--detalle]
cargo run --release -p traze-bench -- --tamanos
cargo run --release -p traze-bench -- --velocidad
cargo run --release -p traze-bench -- --video [--rapido] [--exigir-metas] [--solo <fila>] [--limites] [--velocidad]
cargo run --release -p traze-bench -- --integracion [--rapido] [--exigir-metas] [--solo <fila>]
cargo run --release -p traze-fuzz -- [--entradas 1000000] [--semilla N]
```

## Pantalla y mensajería (H5)

`--pantalla` corre las filas de H5. Cada fila fija su tamaño: 1080x1350 o 2000x1500. Son 10.000 pruebas a ciegas y 3.000
con el original.

- **Mensajería**: reduce el lado largo a 1.280 píxeles, solo si es mayor, y comprime en JPEG 4:2:0 con calidad 70. Hay otra
  versión a 1.600. Es un perfil genérico: tamaño, calidad y submuestreo son valores corrientes, no los de una app
  concreta. Las fotos de 4000x3000 van en `--tamanos`.
- **Captura de pantalla**: el modelo y sus parámetros están en la
  [bitácora](investigacion/2026-12-25-captura-de-pantalla.md).
- **Error de esquina**: distancia mayor entre dónde pone la geometría hallada las cuatro esquinas del original y dónde
  están, sobre el lado corto. Se mide con la geometría extendida a la foto entera, y los fallos cuentan.
- **Banda visible**: una franja clara de 8 % del alto, puesta antes de la huella, que se recorta o se difumina. La capa
  visible de verdad llega en H6.
- Las filas sin culpable sortean uno de los ataques de H5, menos el recorte de la banda, que deja un archivo limpio
  idéntico al original.

## Códec propio (H6)

`cargo run --release -p traze-bench -- --codec`. Clips de 480x270 y 300 cuadros, con los tres canales. Solo el primer
cuadro va completo; los demás se predicen con bloques de 16x16 y llevan el residuo en DCT 8x8. Alta, media y baja
cuantizan con la tabla de JPEG multiplicada por 60, 750 y 2500 %. Se calibraron solo por el PSNR en Y contra la
entrada, con la semilla de calibración y 12 clips: 40,0, 34,2 y 29,7 dB de media, con unos 4 dB de variación entre
clips. Una prueba fija los tres rangos. La fila con pérdida quita el 10 % de los cuadros
antes de codificar. Van 1.000 pruebas a ciegas, 300 con el original y 1.000 en cada fila sin culpable: clip limpio,
llave equivocada y contenido equivocado, los tres en calidad media.

## Integración (H6)

`cargo run --release -p traze-bench -- --integracion` corre las filas del códec propio y estas filas de imagen, que
marcan y detectan por `traze_core::archivo`, sobre los bytes del archivo:

- **Tres capas** (texto visible, huella y metadatos) en 1080x1350: sin ataque, con la banda recortada, con la banda
  difuminada y tras el perfil de mensajería a 1.280. Al volver a guardar la imagen se pierden los metadatos.
- **Llave de otro cliente** y **llave rotada**, en 256x256 y solo con la huella.

La corrida completa usa 10.000 pruebas por fila de imagen (3.000 con el original en 1080x1350) y las del códec ya
indicadas. Con `--rapido`, que es lo que corre la CI, las filas de imagen van con 100 pruebas y las de video con 75 a
ciegas y 10 en cada fila sin culpable.

La detección por HTTP igual a la CLI no es una fila: la cubre byte a byte `crates/cli/tests/servicio.rs`.

## AV1 (H5)

`cargo run --release -p traze-bench --features av1 -- --av1`. Clips de 3 s en 480x270, con los tres canales. rav1e 0.7 con
velocidad 10 y cuantizador constante: 120 es la calidad media y 180 la baja. Equivalen a 30 y 45 en la escala de 0 a 63
del codificador de referencia. Van 1.000 pruebas a ciegas, 300 con el original y 1.000 por fila sin culpable: codificar
manda en el tiempo. Con 0 falsas en 1.000 la tasa queda bajo 0,3 % con 95 % de confianza, y no alcanza para afirmar 0,1 %.
