# Decisiones de arquitectura

Cada decisión tiene número fijo. Si una se cambia, se agrega una ampliación con fecha debajo; no se
borra lo anterior. Las marcadas "del plan" vienen de PLAN.md y solo cambian si el dueño lo pide.

## DEC-001. Rust puro y dependencias mínimas (del plan)

Solo cuatro crates externos con propósito: `image` (PNG, JPEG y WebP), `clap` (CLI), `axum` (servicio
HTTP) y `rav1e` (solo como ataque). `tokio` entra como requisito de axum y solo en `traze-service`.
DCT, FFT, log-polar, máscara, código corrector, Tardos, resincronización, Y4M, códec de ataque,
generador pseudoaleatorio y pruebas de propiedades se escriben a mano. Sin ffmpeg ni binarios del
sistema.

**Ampliación 2026-12-25 (H6):** axum se usa con sus features `http1`, `tokio` y `multipart`, y sin las de por defecto.
`multipart` trae `multer`, `encoding_rs` y `spin`. Quitar las demás deja fuera `serde_json` y `tracing`.

**Por qué:** el proyecto es investigación propia y auditable; una dependencia de marca de agua o de
procesamiento de señal escondería justo lo que se quiere demostrar.

## DEC-002. Los ataques miden, no remueven (del plan)

`traze-attacks` modela degradaciones realistas con parámetros y semilla. No hay ataques dirigidos a
estimar y restar la huella, ni un binario que encadene ataques sobre archivos arbitrarios.

## DEC-003. Solo medios sintéticos (del plan)

Toda imagen y todo video de pruebas y benchmark sale de `traze-synth` con semilla. Se cubren escenas
que estresan la máscara: degradados, ruido 1/f, figuras con bordes, texturas finas, zonas planas y
video con paneo, objetos en movimiento y cortes. `.gitignore` excluye PNG e Y4M para no subir medios.

## DEC-004. Solo se marca la luminancia (del plan)

RGB pasa a YCbCr (BT.601 de rango completo); se marca Y y Cb, Cr vuelven intactos. La compresión
conserva Y mejor que el color y el ojo tolera más en Y bien enmascarada.

## DEC-005. Embebido DCT 8x8 en frecuencias medias con espectro ensanchado y máscara (del plan)

DCT-II 8x8 ortonormal. Cada bit se reparte con una secuencia ±1 sembrada por la llave sobre muchos
coeficientes de frecuencia media (bajas se ven, altas no sobreviven a JPEG). La amplitud por
coeficiente la da una máscara perceptual por textura y luminancia. La carga se repite en un mosaico
periódico: da redundancia contra el recorte y permite recuperar la traslación por autocorrelación.

**Ampliación 2026-12-25 (H5):** el formato 4 escribe primero la frecuencia (1,1) en todos los bloques y sube un poco la
amplitud mínima. En un bloque plano, las demás se pierden cuando la copia se reduce a la mitad y pasa por JPEG. En fotos
de más de 1.400 píxeles de lado largo la huella se escribe en celdas de varios píxeles, a la escala que tendrá la copia
después de una app. Bitácora: docs/investigacion/2026-12-25-reducir-y-comprimir.md.

AV1 se mide con los cuadros reconstruidos de rav1e, que solo codifica. Son los que ve quien reproduce: se comprobó
decodificando cuatro cuadros intra con un visor ajeno al repositorio, y la diferencia máxima fue de 1 nivel por el
redondeo del visor (`crates/attacks/examples/av1_a_avif.rs`).

## DEC-006. Resincronización: ciega e informada (del plan)

- Ciega: plantilla de picos en la magnitud de la DFT, sembrada por la llave. La magnitud de la DFT no
  depende de la traslación; en log-polar (Fourier-Mellin) escala y rotación son traslaciones que se
  encuentran por correlación. La traslación sale de la autocorrelación del mosaico.
- Informada: correlación de fase contra el original que guarda la plataforma.
- Video: cada cuadro sospechoso se empareja con uno del original por rasgos.

**Ampliación 2026-12-23 (H2):** la plantilla no se suma como senoides aparte. Uno de cada cuatro bloques
lleva signos fijos de la llave y el dibujo se repite cada 64 px, así que sus picos caen en múltiplos de
1/64 de ciclo por píxel. La traslación no puede salir solo de la autocorrelación: esa medida da el
período y no dónde empieza, y en 256x256 cabe un solo mosaico. Sale de plegar la copia cada 64 px contra
la plantilla y de probar las 16 posiciones del mosaico de 256 px. La plantilla es la misma en todos los
archivos de una llave: quien junte muchas copias del mismo cliente podría promediarla y estorbar el modo
ciego. No le sirve para acusar a otro, porque la carga sí depende del contenido. Detalle en
docs/investigacion/2026-12-23-plantilla-y-log-polar.md.

**Ampliación 2026-12-24 (H4):** en video la geometría es una sola para todo el clip. A ciegas se promedian las
ventanas ya blanqueadas de varios cuadros y la plantilla se busca en ese promedio. Con el original, el rectángulo
se elige por parecido de miniaturas. El rasgo de un cuadro es su luminancia media en 16x9 celdas, y el
emparejamiento es programación dinámica con un costo fijo por salto. Un clip con zoom o recorte que cambia de un
cuadro a otro no está cubierto.

**Ampliación 2026-12-25 (H5):** la geometría es una homografía. En cada ventana primero se ajusta plana y la perspectiva se
acepta solo si mejora la correlación más de 4 %. Si ninguna escala da una candidata segura se prueban, una por una, las
escalas sin giro, que es lo que hace una app. Si ninguna ventana basta, las dos mejores geometrías se extienden a
toda la copia. Todo eso mira solo la plantilla. Después de acusar, `imagen::geometria_completa` ajusta la geometría a la
foto entera, sin cambiar la acusación.

## DEC-007. Carga, código corrector y decodificación suave

La detección no decide bits: produce una correlación con signo por posición. Esa salida suave
alimenta tanto el código corrector (copia única) como el puntaje de Tardos (mezclas). El código
corrector exacto se elige en la sesión 1 con medición, escrito a mano, y se registra aquí como
ampliación.

**Ampliación 2026-12-23 (H1):** el código elegido es Reed-Muller RM(1,9), biortogonal [512,10,256],
decodificado por máxima verosimilitud con la transformada de Walsh-Hadamard sobre las correlaciones
suaves. Lleva los 10 bits del identificador de H1. Umbral de acusación medido en 5,5σ para copia única.
Detalle en docs/notas/H1.md.

**Ampliación 2026-12-23 (cierre de H1):** el código pasa a ser [512, 10, 240]: las 512 palabras
lineales de RM(1,9) más esas mismas sumadas a una forma cuadrática. RM(1,9) completo contiene el
complemento de cada palabra, y un registro corrido 4 píxeles acusaba al comprador complementario (300
de 300 en la sonda). Ahora una correlación negativa no acusa a nadie. El puntaje es
`<r, palabra> / |r|`, con cota de Hoeffding: vale con cualquier ruido y número de posiciones, y nunca
pasa de 22,6σ. El umbral es 6,86σ con una llave, corregido por 4.096 geometrías; reemplaza al de 5,5σ.
Detalle en docs/investigacion/2026-12-23-revision-adversa-h1.md.

## DEC-008. Acusación con Tardos simétrico (del plan)

Unos 600 bits para 1.000 compradores, hasta 3 coludidos y error de 1e-3. Probabilidades por posición
con distribución arcoseno recortada y puntaje simétrico, que suma evidencia también de las posiciones
en 0. Umbral de partida unos 4,75σ sobre la distribución de inocentes, ajustado con datos.

**Ampliación 2026-12-23 (H3):** 600 posiciones y 1.024 palabras por archivo, con la arcoseno recortada a
[0,3; 0,7].

- **Puntaje:** el simétrico, lineal en la correlación sin decidir. Se divide por una desviación algo mayor que
  la exacta, y así la cola de un inocente tiene la cota `exp(-t²/2)` (Kearns y Saul).
- **Por qué vale en una mezcla:** la palabra de un inocente nunca entró en la imagen. Dadas las probabilidades
  del código, es independiente de lo que se mida, sea promedio, regiones, ruido o una geometría equivocada.
- **Umbral:** 6,69σ en ciego con un candidato y 7,03σ con el original. El 4,75σ del plan cuenta un archivo y
  una geometría; el detector prueba miles. La calibración con datos queda por debajo de estos valores y el
  umbral no se baja hasta ella: preferimos perder margen antes que acusar a un inocente.
- **Más coludidos:** hallado el primero, se quita de la correlación lo que él explica y se busca el siguiente,
  hasta tres, con un umbral que cuenta los conjuntos posibles de culpables. Entre las dos etapas, la cota de
  acusar a algún inocente es 5e-4 por detección con hasta tres coludidos.
- **Derivación:** probabilidades y palabras salen de HMAC con llave, versión y contenido. Cada comprador tiene
  su propia derivación: si todas las palabras salieran de un solo generador, quien reconstruyera la suya
  podría calcular las demás.
- **Lo que no cubre:** mezclas que eligen el símbolo minoritario en cada posición, cuatro o más copias por
  regiones, y tres copias reducidas y comprimidas.

Detalle en docs/investigacion/2026-12-23-tardos-suave.md.

**Ampliación 2026-12-24 (H4):** en video se suman las correlaciones por posición de todos los cuadros y se
normaliza una vez, por la energía de la suma. No se suman puntajes por cuadro: los cuadros vecinos se parecen y
esa cuenta acusaría a inocentes. La cota no supone independencia entre cuadros. El umbral es de 6,64 σ en los dos
modos con una llave y un contenido, y cuenta intentos con distinto número de cuadros, ventanas, octavas,
geometrías y posiciones del mosaico.

**Ampliación 2026-12-25 (H5):** el umbral sube a 6,78σ en ciego y 7,08σ con el original, por las geometrías nuevas y la
versión 4. La cota también responde si una coalición de hasta 3 sin la llave puede acusar a un inocente: no más de 5e-4
por detección en cualquiera de los dos modos. Son 2,5e-4 por la primera acusación y otro 2,5e-4 por buscar a los
siguientes. Medido con 10.000 coaliciones por estrategia, 0 inocentes acusados. No valía con los formatos 1 y 2, que usan
un código público; por eso se retiraron (DEC-029). Detalle en docs/seguridad/MODELO-DE-AMENAZAS.md.

## DEC-009. Calibración separada de la medición (del plan)

Al menos 10.000 pruebas por ataque. El umbral se calibra con un rango de semillas
(`SEMILLA_CALIBRACION`) y se mide con otro (derivado de `SEMILLA_BASE`). Nunca se mide sobre las
semillas con que se calibró. Los archivos limpios sin marca cuentan en las acusaciones falsas.

## DEC-010. Tres capas en una pasada (del plan)

Visible (texto del comprador, disuade), invisible (prueba) y metadatos (barata, fácil de borrar). Se
escriben en una sola pasada. Solo la invisible es investigación; el benchmark incluye una fila que
quita la visible y borra los metadatos.

## DEC-011. Privacidad y llaves por cliente (del plan)

El motor recibe un token opaco y lo devuelve al detectar; no guarda ni ve datos del comprador. Cada
cliente tiene su llave de 32 bytes, de la que se derivan las semillas de ensanchado, plantilla y
Tardos por contenido. Las llaves no se escriben en el repositorio ni pasan como argumento de la CLI;
se leen de un archivo fuera del repositorio o de una variable de entorno. `LlaveCliente` no se imprime
en logs.

**Ampliación 2026-12-23 (H1):** la derivación de semillas usa SipHash-2-4 escrito a mano con cada
mitad de la llave, un byte de dominio distinto por propósito y las dos salidas combinadas con XOR.
Choca con la propuesta DEC-016 (HMAC-SHA256); queda así hasta que el dueño decida.

**Ampliación 2026-12-23 (cierre de H1, corrige la anterior):** SipHash se borró del código. La
derivación es HMAC-SHA256 según DEC-016. El contenido también entra en la derivación: es el SHA-256 de
los bytes del archivo original. Con el contenido fijo de antes, la huella de un archivo acusaba al
mismo comprador al compararla con otro original. Consecuencias: la plataforma guarda el original byte a
byte, y el modo ciego de H2 necesita recibir el identificador de contenido o una lista de candidatos.

## DEC-012. El núcleo es la librería (del plan)

Toda la lógica vive en `traze-core`. `traze-cli` y `traze-service` solo traducen entradas y
salidas. El servicio expone `POST /v1/embed` y `POST /v1/detect` y corre en un contenedor pequeño.
Integrar Traze en otro producto se hace como cliente externo de esa API, fuera de este repositorio.

## DEC-013. Workspace en seis crates

`core`, `synth`, `attacks`, `bench`, `cli`, `service`. `synth` y `attacks` no dependen entre sí;
`bench` los une. `rav1e` queda detrás de la feature `av1` de `attacks` para no alargar la compilación
diaria. El generador pseudoaleatorio propio (xoshiro256**) vive en `core::rng` para que la misma
semilla fije medios, ataques, código y benchmark.

## DEC-014. Video como cuadros (del plan)

Y4M 4:2:0 de 8 bits y secuencias PNG numeradas, con lector y escritor propios. MP4, MOV y HEIC los
convierte el cliente. Audio fuera de alcance.

**Ampliación 2026-12-24 (H4):** la palabra completa va en cada cuadro, con el formato v3 y el identificador del clip
como contenido. No se reparte en segmentos como decía el roadmap. Un prototipo mostró que repartir pierde entre 4
y 10 σ con un solo cuadro y gana como mucho 2 σ donde ya sobraban 12
([bitácora](investigacion/2026-12-24-reparto-temporal.md)). El identificador de un Y4M es el SHA-256 del archivo;
el de una carpeta PNG, el de los bytes de sus archivos en orden numérico. Solo se admite video progresivo. Si la
cabecera no dice el rango, se toma el limitado (16 a 235).

---

Las decisiones siguientes las introduce la planeación ampliada del 2026-12-23. Todas están en estado
**propuesta, pendiente de OK del dueño**: no cambian ninguna decisión "del plan" ni ninguna meta.

## DEC-015. Formato de carga versionado (adoptada por delegación del dueño el 2026-12-23, reversible)

Toda carga empieza con la versión del algoritmo y el identificador de la llave. Cada versión fija sus
parámetros (banda, período, código corrector, plantilla, Tardos). El detector conserva las versiones
anteriores y las prueba en orden, corrigiendo el umbral por el número de hipótesis. Un cambio que
rompa la detección de archivos ya marcados es cambio mayor de semver.

**Ampliación 2026-12-23 (H1):** la versión (16 bits) y el identificador de llave (8 bits) no gastan bits
del código: van ligados a la derivación y el detector los prueba como hipótesis, con el umbral
corregido por Bonferroni. Los 10 bits del código quedan para el comprador. Doblar el número de llaves
sube el umbral unas 0,1σ. Especificación en docs/tecnico/FORMATO-DE-CARGA.md.

**Ampliación 2026-12-23 (H2):** la plantilla cambia lo que se escribe, así que H2 estrena la versión 2 y
marca con ella. El detector informado prueba la 2 y la 1; las doradas de la 1 no cambiaron. Una copia
marcada con la 1 no tiene plantilla y solo se detecta con el original. La palabra de Tardos de H3, que el
roadmap llamaba v2, pasa a ser la versión 3.

**Ampliación 2026-12-23 (H3):** se marca con la versión 3, que cambia solo la palabra: misma plantilla, mismos
coeficientes y mismo mosaico que la 2. El detector informado prueba la 3, la 2 y la 1; el ciego, la 3 y la 2,
con una sola búsqueda de geometría. El umbral cuenta todas. Las versiones 1 y 2 son de una sola copia: si tres
o más palabras tienen señal, el detector informa una mezcla ambigua y no acusa a nadie, porque el código
corrector puede señalar a un comprador que no participó.

**Por qué:** los archivos marcados viven años; cambiar el algoritmo no puede dejar sin detección lo
ya entregado.

**Ampliación 2026-12-25 (H5):** se marca con la versión 4, con palabra igual a la de la 3 y plantilla propia. En imagen y
en video se prueban la 4 y, si no acusa, la 3 con la búsqueda que ya tenía. Las versiones 1 y 2 dejan de leerse (DEC-029).
Es una excepción a la regla de conservar las anteriores: una versión que permite acusar a un inocente se retira, y si
alguna vez se hubiera publicado, el retiro sería cambio mayor de semver.

## DEC-016. Derivación con HMAC-SHA256 escrito a mano (aprobada por el dueño el 2026-12-23)

Las semillas se derivan con HMAC-SHA256 sobre (llave, versión, contenido, propósito) con etiquetas de
dominio fijas. SHA-256 y HMAC se escriben a mano en `core::llaves` y se validan con los vectores
oficiales (FIPS 180-4 y RFC 4231). xoshiro256** solo expande la semilla ya derivada.

**Por qué:** DEC-001 prohíbe crates de criptografía; un generador no criptográfico sembrado
directamente con la llave permitiría recuperarla desde salidas observadas. Un primitivo estándar con
vectores oficiales es auditable aunque esté escrito a mano.

## DEC-017. Arnés de propiedades y fuzzing propios (adoptada por delegación del dueño el 2026-12-23, reversible)

Las pruebas de propiedades y el fuzzing usan un arnés escrito en el repositorio sobre `core::rng`, sin
crates externos. El arnés reporta la semilla que falla y reduce el caso. El fuzzing vive en un crate
interno no publicado.

**Por qué:** PLAN.md pide pruebas de propiedades escritas a mano y DEC-001 limita las dependencias.

**Ampliación 2026-12-24 (H4):** el crate es `crates/fuzz-propio` y su primer objetivo es el lector Y4M. La memoria
se comprueba por la capacidad de los búferes del lector, sin un asignador contador, que pediría `unsafe`
(DEC-019).

## DEC-018. Rotación de llaves por identificador (adoptada por delegación del dueño el 2026-12-23, reversible)

Cada llave de cliente tiene un identificador corto no secreto que viaja en la carga. Un cliente tiene
una llave activa para embeber y cero o más llaves anteriores solo para detectar. Rotar no invalida
archivos ya marcados.

## DEC-019. Rendimiento sin crates externos (adoptada por delegación del dueño el 2026-12-23, reversible)

SIMD con `std::arch` detrás de detección en tiempo de ejecución y siempre con un camino escalar de
referencia, que es el que fijan las doradas. Paralelismo con `std::thread::scope`. El único `unsafe`
permitido está en el módulo SIMD.

## DEC-020. Regresión dorada por semilla y hash (adoptada por delegación del dueño el 2026-12-23, reversible)

Las doradas guardan hashes SHA-256 de salidas deterministas generadas por semilla, nunca medios. Se
actualizan solo a propósito con el motivo en el commit.

## DEC-021. Observabilidad sin crates externos ni datos personales (adoptada por delegación del dueño el 2026-12-23, reversible)

El servicio escribe líneas JSON a stderr con una lista blanca de campos y expone métricas en formato
de texto escrito a mano. Nunca se registran tokens, llaves, nombres de archivo ni bytes de medios.

## DEC-022. Semver, MSRV y superficie pública mínima (adoptada por delegación del dueño el 2026-12-23, reversible)

`traze-core` sigue semver desde 0.1; la MSRV se declara en `rust-version` y se prueba en la CI. Lo que
no usan la CLI ni el servicio es `pub(crate)`. La API HTTP se versiona por prefijo (`/v1/`).

## DEC-023. Regla de no retroceso (adoptada por delegación del dueño el 2026-12-23, reversible)

Ninguna fila del benchmark puede retroceder más de 1 punto de aciertos ni pasar su meta de falsas
respecto al CSV de referencia del último hito cerrado. La CI lo verifica.

## DEC-024. Límites de entrada (adoptada por delegación del dueño el 2026-12-23, reversible)

Se valida antes de decodificar: máximo 100 MP por imagen, lado máximo 20.000 px, máximo 54.000
cuadros por clip (30 min a 30 cps), cuerpo HTTP máximo configurable con 256 MB por defecto. Valores
ajustables por configuración, nunca ilimitados.

**Ampliación 2026-12-24 (H4):** en Y4M, además, la línea de cabecera y la de cada cuadro admiten 1.024 bytes, y el
búfer del cuadro crece con los bytes que llegan y no con los que la cabecera promete.

## DEC-025. Bitácora de investigación (adoptada por delegación del dueño el 2026-12-23, reversible)

Cada experimento numérico deja una entrada en `docs/investigacion/` con pregunta, método, semilla,
resultado y decisión. Las entradas no se borran. Los prototipos viven fuera del núcleo.

## DEC-026. Herramientas de CI no son dependencias (adoptada por delegación del dueño el 2026-12-23, reversible)

cargo-deny, cargo-audit y la instrumentación de cobertura del toolchain corren en la CI como
herramientas, no entran a `Cargo.toml` y no cuentan para el límite de DEC-001.

## DEC-027. Hitos H7 (endurecimiento) y H8 (v1.0 pública) (adoptada por delegación del dueño el 2026-12-23, reversible)

Después de H6 se agregan dos hitos: H7 para seguridad, fuzzing, rendimiento final y falsos positivos
a gran escala; H8 para API estable, documento técnico y release pública. El orden de H1 a H6 no cambia.

## DEC-028. El modo ciego recibe contenidos candidatos (adoptada por delegación del dueño el 2026-12-23, reversible)

El contenido entra en la derivación (DEC-011), así que sin el original el detector no sabe qué huella
buscar. Recibe una lista de identificadores de contenido candidatos. El caso normal es uno: la
plataforma sospecha de un archivo concreto. La geometría se estima una sola vez, con la plantilla, y cada
candidato se prueba sobre ella. El umbral descuenta por Bonferroni las 640 geometrías posibles, las
llaves y los candidatos: 6,59σ con un candidato y 7,25σ con 100.

**Por qué:** la alternativa era quitar el contenido de la derivación, y con eso volvía el defecto de H1,
donde la huella de un archivo acusaba al mismo comprador en otro.

**Límites:**
- Si el archivo verdadero no está en la lista, no hay acusación. Cómo armar la lista (catálogo del
  cliente, búsqueda por parecido) queda fuera del motor.
- El tope es de 10.000 candidatos por llamada. Está medido con 1 y con 100.
- Cada candidato cuesta margen. Donde la señal ya es débil, como en escala con JPEG, se nota antes.
- Cubre escalas de 0,45 a 2,2. Reducir y además comprimir fuerte lo rompe, sin acusar a nadie.
- El umbral vale mientras la geometría se elija solo con la plantilla. Si algún día se elige mirando la
  carga, hay que contar esas pruebas también.

**Ampliación 2026-12-25 (H5):** las geometrías posibles pasan de 640 a 800 por versión, y el umbral es de 6,78σ con un
candidato y 7,43σ con 100. Reducir y comprimir a la vez ya no lo rompe hasta 0,5× con JPEG 75 en tamaños reales.

## DEC-029. El detector deja de leer los formatos 1 y 2 (adoptada por delegación del dueño el 2026-12-25, reversible)

Una copia marcada con los formatos 1 o 2 ya no acusa a nadie, ni en imagen ni en video. Quedan la 3 y la 4.

**Por qué:** su código corrector es público. Quien conoce su índice conoce su palabra, y dos compradores que comparan sus
copias pueden escribir la de un tercero. En la medición, 9.973 de 10.000 inocentes elegidos así pasaban el umbral. Nunca
hubo una versión pública que escribiera esos formatos, así que no hay copias en la calle que se pierdan.

**Qué se conserva:**
- Los umbrales. Siguen contando las hipótesis de las cuatro versiones aunque se prueben dos. Sobran, y por eso la cota
  real en imagen es menor que la declarada y todo lo medido antes del retiro sigue valiendo.
- El código que escribe las versiones 1 y 2, y sus pruebas doradas. Sirve para comprobar que ya no acusan y para el ataque
  de prueba `crates/core/tests/incriminacion.rs`.

**Consecuencia:** ya no hace falta la respuesta "mezcla ambigua", que existía por la versión 2.

**Para revertir:** volver a poner la versión en `SOPORTADAS` y `CIEGAS` (carga.rs) y restaurar su decodificador. No sube el
umbral. Habría que aceptar la acusación fabricada.

## DEC-030. La detección por HTTP no muestra puntaje y tiene cupo (propuesta el 2026-12-25 al construir H6, reversible, por revisar con el dueño)

`POST /v1/detect` responde a quién se acusa, o a nadie, y el contenido. No trae puntaje, umbral ni nada que dependa de
ellos. Cada cliente tiene 100 detecciones cada 24 horas por defecto, en una ventana que se desliza. `traze detect --formato
json` da los mismos bytes, y `--puntaje` agrega el detalle en la CLI, donde quien corre ya tiene la llave.

El operador puede mostrar puntajes con `TRAZE_MOSTRAR_PUNTAJE=acepto-el-riesgo`. `/metricas` pide un acceso de operador,
porque sus contadores dicen si una detección acertó.

**Por qué:** la cota de acusar a un inocente supone que nadie ajusta el archivo mirando el puntaje. Sin puntaje, la cota
se suma por consulta. El argumento está en el modelo de amenazas.

## DEC-031. Un cálculo cortado conserva su turno (propuesta el 2026-12-25 al construir H6, reversible, por revisar con el dueño)

El cálculo corre fuera del runtime asíncrono y no se puede interrumpir sin tocar el detector. Al pasar el tiempo máximo se
responde 503 y el cálculo sigue hasta terminar, con su turno, su lugar y su memoria reservada. Un cliente usa como mucho la
mitad de los turnos y de la memoria.

**Descartado:** liberar el turno al cortar. Cada reintento sumaría un cálculo más y la máquina se saturaría.

## DEC-032. Capa visible y metadatos (propuesta el 2026-12-25 al construir H6, reversible, por revisar con el dueño)

- El orden es visible, invisible y metadatos. La máscara de la huella ya ve el texto.
- El texto usa una tipografía propia de 5x8 con letras latinas. Lo que no puede dibujar es un error y no un hueco.
- Los metadatos llevan versión, identificador de llave y una referencia: HMAC de la llave sobre el contenido y el índice,
  recortado a 16 bytes. El plan ponía el token. La referencia no dice el índice ni liga dos archivos del mismo comprador,
  y quien tiene la llave la resuelve con `traze inspect`.
- WebP no lleva metadatos.

## DEC-033. El servicio solo recibe imágenes (propuesta el 2026-12-25 al construir H6, reversible, por revisar con el dueño)

Un Y4M de 1080p ocupa 3,1 MB por cuadro y llena los 256 MB en menos de 90. El video se responde con 415
`video_no_admitido` y se marca con la CLI. Reabrirlo pide leer y escribir en streaming y otro límite de tiempo.
