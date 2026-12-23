# Traze (antes Rastro): plan inicial

Motor de marca de agua invisible por comprador y rastreo de filtraciones, para imágenes y video.
Proyecto nuevo, hecho desde cero, con repositorio propio y licencia MIT. Propuesta aprobada por el
sponsor el 2026-12-13.

## Qué es

Cuando una plataforma de contenido pago entrega un archivo, el motor produce una copia distinta para
cada comprador, con una huella invisible resistente a colusión. Si una copia se filtra, el detector
recibe el archivo filtrado (aunque esté degradado o mezclado con otras copias) y devuelve qué copia es,
con un nivel de confianza y una probabilidad acotada de acusar a un inocente.

## Reglas que no se negocian (condiciones del sponsor)

- **Todo es trabajo propio.** Nada de código, datos, medios, esquemas ni configuración de ningún
  producto existente. El repositorio arranca vacío.
- **Sin librerías de marca de agua.** El embebedor, el detector y la suite de ataques se escriben a mano.
- **Solo medios sintéticos**, generados por scripts del propio repositorio. Nunca medios reales.
- **Sin binarios del sistema.** Rust puro y sin ffmpeg. El video entra y sale como secuencias de
  cuadros (Y4M y PNG).
- **El objetivo no es quitar marcas.** Los ataques existen solo para medir cuánto sobrevive la marca, y
  el repositorio no publica un pipeline genérico para removerlas.
- **La interfaz web nunca es el núcleo.** El núcleo es una librería con su CLI, y el servicio HTTP es
  una capa delgada encima.
- Categoría: Developer tools and libraries.

## El núcleo difícil: detectar aunque la copia pierda la alineación

Una filtración real llega recortada, reescalada, rotada, recomprimida por apps de mensajería, con
cuadros perdidos o cambiados de ritmo, o grabada de una pantalla. El detector debe hacer tres cosas:

1. **Realinear la señal.**
   - Modo ciego: una plantilla de sincronización en la magnitud de Fourier; escala y rotación en
     coordenadas log-polares; traslación por el mosaico periódico de la carga.
   - Modo informado: registro contra el original, que guarda la plataforma.
   - Video: tiempos de cuadro por coincidencia de rasgos de cada cuadro con la secuencia original.
2. **Decodificar.** La carga va repartida en coeficientes DCT de frecuencia media, con máscara
   perceptual y código corrector de errores.
3. **Acusar.** Código de Tardos simétrico, de unos 600 bits para 1.000 compradores, hasta 3 coludidos
   y un error de 10⁻³. El umbral de acusación se calibra con datos empíricos.

## Tres capas en una sola pasada

El motor escribe las tres capas a la vez: marca visible con el usuario del comprador (disuade), huella
invisible (prueba) y una etiqueta de metadatos (barata y fácil de borrar). Solo la capa invisible es
investigación. Se prueba que sobreviva aunque recorten o difuminen la marca visible y borren los
metadatos.

## Privacidad

El motor recibe un token opaco del comprador y lo devuelve al detectar. A quién corresponde cada token
lo sabe solo la plataforma cliente. Cada cliente tiene sus propias llaves.

## Formatos

- Imágenes JPEG, PNG y WebP, con el crate `image`, que es Rust puro.
- Video como secuencias de cuadros Y4M o PNG. El cliente convierte MP4 o MOV a cuadros y de vuelta.
- Fuera de alcance: HEIC (lo convierte el cliente) y audio (sería un proyecto aparte).

## Meta medible

Con N = 1.000 compradores por archivo y al menos 10.000 pruebas por ataque:

- Al menos 95 % de compradores bien identificados en cada ataque de una sola copia.
- Como máximo 0,1 % de acusaciones falsas, incluidos archivos limpios sin marca.
- En mezclas de 2 y 3 copias, al menos 80 % de pruebas con un coludido real identificado, con el mismo
  límite de acusaciones falsas.
- Invisibilidad: PSNR de al menos 40 dB y SSIM de al menos 0,98.
- Velocidad: marcar una imagen de 12 MP en menos de 300 ms en un núcleo; video 1080p más rápido que
  el tiempo real.

## Benchmark público

Una tabla por versión, con una fila por ataque y una columna por modo (ciego o informado). Ataques:

- recorte del 10 al 50 %;
- escala de 0,5 a 2×;
- rotación de ±5°;
- JPEG de calidad 50 a 95;
- recompresión tipo app de mensajería;
- quitar la marca visible y borrar los metadatos;
- cuadros perdidos;
- cambio de ritmo;
- recodificación (JPEG por cuadro, AV1 con rav1e en Rust puro y el códec propio pequeño);
- captura de pantalla simulada;
- mezclas de 2 y 3 copias.

Cada fila reporta la exactitud de identificación, las acusaciones falsas y el margen de confianza.
Corre con un solo comando y semilla fija, y la CI falla si alguna fila queda por debajo de su meta.

## Sesiones

1. **Rebanada difícil en imagen.** Generador de imágenes sintéticas, embebido DCT con máscara
   perceptual, detección informada, ataques de recorte, escala y JPEG, y la primera tabla.
2. **Resincronización ciega.** Plantilla de Fourier, log-polar y traslación por mosaico. Se agregan la
   rotación, los recortes fuertes y la columna del modo ciego.
3. **Colusión.** Código de Tardos, puntaje de acusación, calibración de falsos positivos y mezclas de 2
   y 3 copias.
4. **Video.** Lectura y escritura de Y4M y PNG en Rust puro, reparto temporal de la huella,
   resincronización de cuadros, cuadros perdidos, cambio de ritmo y JPEG por cuadro.
5. **Pantalla y mensajería.** Simulador de captura (perspectiva, moiré, gamma), perfil de app de
   mensajería, quitar la marca visible y borrar los metadatos. AV1 con rav1e.
6. **Superficie de integración y códec propio.** Códec pequeño entre cuadros (compensación de movimiento
   por bloques más residuo DCT cuantizado), embebido de tres capas en una pasada, servicio HTTP
   delgado con Axum en infraestructura propia (embed y detect, llaves por cliente), corrida completa del
   benchmark y documentación.

Cada sesión cierra con las pruebas en verde, la diferencia del benchmark contra la sesión anterior y
una nota de qué falló y por qué.

## Stack

Rust puro. Escritos a mano: DCT, FFT, remuestreo log-polar, máscara perceptual, código corrector,
Tardos, resincronización, Y4M, códec de ataque y suite de ataques. Crates externos solo para
`image` (PNG, JPEG y WebP), la CLI (clap), el servicio HTTP (axum) y rav1e, que solo se usa como
ataque. Pruebas de propiedades para las transformadas. CI en GitHub Actions. Contenedor pequeño para
el servicio HTTP.

## Pendiente antes de la sesión 1

- Elegir el nombre definitivo y crear el repositorio público en la cuenta propia.
- Escribir el README con las reglas de esta página y la licencia MIT.
- Fijar las semillas y el formato de la tabla de benchmark antes de escribir el primer embebedor.
