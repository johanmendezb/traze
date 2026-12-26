# Cambios

## H6, en curso

### Agregado
- Servicio HTTP con `POST /v1/embed`, `POST /v1/detect`, `GET /salud` y `GET /metricas`. Cada cliente entra con su acceso y
  usa solo sus llaves, con rotación. Solo imágenes.
- Límites de tamaño, memoria, peticiones y tiempo por cliente y en total, y un cupo de detecciones.
- Tres capas en una pasada: texto visible con tipografía propia, huella invisible y una referencia opaca en los metadatos.
- `traze keygen` y `traze inspect`, salida JSON en `embed`, `detect` e `inspect`, y opciones para cada capa.
- Contenedor con un binario estático, sin privilegios y con construcción reproducible.
- Revisión de dependencias en la CI, guías de integración y operación, y política de versiones.
- Códec propio entre cuadros como ataque del benchmark (`--codec`), en calidad alta, baja y media con cuadros
  perdidos.
- Filas de H6 en el benchmark (`--integracion`): códec propio con sus casos sin culpable, tres capas y llaves de
  cliente, con su trabajo propio en la CI.
- Pruebas de robustez: imágenes extremas contra el detector (con una corrida larga aparte), 5.000 cuerpos dañados
  contra el servicio y un pánico forzado en el cálculo, que responde 500 sin detalles y libera el turno.

### Cambiado
- Las calidades del códec propio se calibraron por PSNR: cerca de 40, 34 y 30 dB. Las anteriores eran demasiado
  suaves para medir algo.
- La versión mínima de Rust declarada es la 1.88. Antes decía 1.80, que no alcanzaba para compilar.
- `traze detect` sale con código 1 si no hay marca. Antes salía con 0.
- `traze embed` se niega a escribir sobre la imagen de entrada. Antes solo protegía el video.
- El archivo de llave nuevo lleva cabecera con versión. Los anteriores se siguen leyendo.

### Seguridad
- La respuesta HTTP de una detección no trae puntaje, para que no sirva de guía a quien ajusta una copia (DEC-030).
- Las llaves se borran de la memoria al soltarlas.
- Los límites de tamaño se aplican al leer la cabecera de la imagen, también a su perfil de color.

### Corregido
- El detector a ciegas ya no se detiene cuando un giro de 90 grados deja un punto un ulp fuera de la copia. No cambia
  ningún puntaje. Lo encontró la prueba de imágenes extremas.

### Cobertura
- `docs/guias/medir-cobertura.sh` mide las líneas de `traze-core` que cubren las pruebas. Corre en su propio
  flujo cada semana y falla bajo el 85 %.

### Versión del binario
- `traze --version` muestra el commit y su fecha. Si se compila fuera de un repositorio git, lo dice.

### Tiempos por etapa
- Con `TRAZE_NIVEL=depuracion` el servicio anota cuánto tardó en decodificar, alinear y detectar cada detección.
  La librería lo da con `archivo::detectar_con_tiempos` y `archivo::Tiempos`.

### Entradas imposibles en `traze-core`
- Ninguna función pública entra en pánico con tamaños 0, 1 o enormes, datos más cortos que las dimensiones,
  índices fuera de rango o JSON muy anidado. Devuelven un resultado vacío, `None`, `NaN` o un error. El recorte de un
  plano descarta lo que queda fuera. No cambia ningún puntaje ni la huella que se escribe.
- `video::Marcador::marcar_y` devuelve un error si el plano no mide ancho por alto, en lugar de detenerse.

### Superficie pública de `traze-core`
- Lo que no usan otros crates ni las pruebas de integración pasó a ser interno. Se quitaron además tres funciones que no
  usaba nadie (`VersionAlgoritmo::es_ciega`, `Complejo::norma` y `Geometria::escala`), y lo que solo usaban las pruebas
  unitarias (la decodificación de máxima verosimilitud y la FFT en doble precisión) se compila solo con ellas.
- `Error`, `Modo`, `VersionAlgoritmo`, `respuesta::Detalle`, `visible::Posicion`, `video::y4m::Rango`, `archivo::Formato`,
  `archivo::Referencia`, `json::Valor`, `archivo::PedidoArchivo`, `capas::PedidoMarca`, `entrada::Limites` y
  `ciego::Parametros` son `#[non_exhaustive]`. Los pedidos se crean con `nuevo`, y los límites y parámetros con
  `default`, y después se ajustan sus campos.
- Elementos públicos (sin contar campos ni métodos; `prueba` solo existe con la feature `arnes`):
  - raíz: `PlanoY`, `Modo`, `Deteccion`, `Acusado`, `VersionAlgoritmo`, `IdLlave`, `IdContenido`, `Error`, `Resultado`, `LlaveCliente`, `TokenComprador`
  - `acusar::calibracion`: `UMBRAL_INICIAL_SIGMA`, `umbral_empirico`
  - `acusar`: `LONGITUD`, `PALABRAS`, `palabra`, `Codigo`, `palabra_de`
  - `afin`: `Afin`, `bicubica`
  - `archivo`: `Formato`, `codificar`, `PedidoArchivo`, `ArchivoMarcado`, `marcar`, `Referencia`, `detectar`, `comprador_de`, `Tiempos`, `detectar_con_tiempos`
  - `capas`: `PedidoMarca`, `indice_de_token`, `marcar_imagen`, `marcar_rgb`, `marcar_con_version`, `solo_plantilla`
  - `ciego`: `Parametros`, `media_en_caja`, `Blanqueada`, `blanquear`, `Candidata`, `Estimador`, `reducir`, `Suma`, `acumular`, `acumular_pila`
  - `color`: `separar`, `luminancia`, `unir`, `sumar_a_luminancia`
  - `dct`: `Bloque`, `directa`, `inversa`
  - `ecc`: `codificar_valor`, `umbral`, `puntajes`
  - `entrada`: `Limites`, `comprobar_cabecera`
  - `espectro`: `Ensanchado`, `pesos_bloque`, `senal_con_celda`, `senal`, `Correlador`
  - `imagen`: `detectar`, `umbral`, `detectar_informado_rgb`, `detectar_informado_forzado`, `suaves_sin_busqueda`, `GEOMETRIAS_CIEGAS`, `CONTENIDOS_MAXIMOS`, `umbral_ciego`, `detectar_ciego_rgb`, `geometria_completa`, `detectar_ciego_forzado`, `suaves_ciegos_sin_busqueda`
  - `json`: `cadena`, `Valor`, `leer`, `validar`
  - `llaves`: `iguales`, `entropia`, `LlaveCliente`, `TokenComprador`
  - `mascara`: `Perfil`, `PERFIL_V2`, `Reparto`, `activos`
  - `mate`: `seno_coseno`, `gauss`
  - `metadatos`: `Metadato`, `leer`
  - `metricas`: `psnr`, `ssim`
  - `plantilla`: `Plantilla`, `Pico`
  - `proyectiva`: `Proyectiva`
  - `registro`: `Geometria`
  - `respuesta`: `Detalle`, `json`
  - `rng`: `Rng`
  - `sha256`: `Sha256`, `sha256`, `Hmac`, `hex`
  - `video::ciego`: `umbral`, `detectar`, `sumas_por_cuadro`
  - `video::informado`: `umbral`, `Informe`, `detectar`
  - `video::marcar`: `Marcador`, `pesos_y`, `en_orden`, `marcar_y4m`
  - `video`: `Clip`
  - `video::png`: `Secuencia`
  - `video::y4m`: `Rango`, `Cabecera`, `Cuadro`, `a_luma`, `Lector`, `Escritor`, `Indexado`
  - `visible`: `Posicion`, `Caja`, `escribir`

## H5, en curso

### Agregado
- Formato de carga v4. A ciegas resiste reducir y comprimir a la vez, como hace una red de mensajería.
- Detección en una foto de pantalla simulada, con perspectiva, muaré, desenfoque, ruido y JPEG.
- Perfil genérico de mensajería, banda visible y AV1 como ataques del benchmark.
- Modelo de amenazas, con el análisis de si una coalición puede acusar a un inocente.

### Límites conocidos
- En un video muy comprimido con AV1 la huella desaparece y casi nunca se acusa.
- La foto de pantalla es simulada y todo se mide sobre archivos sintéticos. H.264 no se ha probado.

### Cambiado
- Se marca con la versión 4 y se lee también la 3.
- El umbral pasa de 6,69 a 6,78 σ a ciegas y de 7,03 a 7,08 σ con el original.

### Quitado
- El detector ya no lee los formatos 1 y 2, ni informa mezclas ambiguas (DEC-029).

### Corregido
- El detector a ciegas podía detenerse con un error al probar una perspectiva con el horizonte dentro de la copia.

### Seguridad
- Dos compradores con copias de formato 1 o 2 podían fabricar una acusación contra un tercero. Ya no es posible.

## H4 (2026-12-24), sin publicar

### Agregado
- Marca y detección en video, sobre Y4M 4:2:0 de 8 bits y carpetas de cuadros PNG numerados.
- Detección sin el original tras quitar, repetir o reordenar cuadros, cambiar el ritmo, recortar, reducir y
  comprimir cada cuadro. Con el original, además se empareja cada cuadro con el suyo.
- `traze embed` y `traze detect` aceptan video. `embed --hilos` elige los hilos y la salida es idéntica con cualquiera.
- Lector Y4M propio con límites comprobados antes de reservar memoria, y un programa que lo prueba con entradas mutadas.
- Benchmark de video con sus ataques, parpadeo, sincronía y velocidad en 1080p.

### Cambiado
- La palabra va completa en cada cuadro. El plan la repartía en segmentos y la medición mostró que no hacía falta.
- La CI corre pruebas, imagen y video en trabajos paralelos.

### Seguridad
- La evidencia de todos los cuadros se normaliza una sola vez. Sumar un puntaje por cuadro acusaba a inocentes.
- La CLI se niega a escribir encima del archivo de entrada.

## H3 (2026-12-24), sin publicar

### Agregado
- Identificación de coludidos cuando se mezclan 2 o 3 copias, con y sin el original. Se listan hasta tres.
- Formato de carga v3 con palabras de Tardos de 600 posiciones.
- Ataques de mezcla por promedio, con pesos y por regiones, y sus filas en el benchmark.
- La detección entrega el puntaje de cada palabra y avisa si la mezcla es ambigua.

### Cambiado
- Se marca con la versión 3. La versión 2 se sigue detectando en los dos modos y la 1 con el original.
- El umbral pasa de 6,59 a 6,69 σ a ciegas y de 6,97 a 7,03 σ con el original.
- La corrida rápida del benchmark usa 40 pruebas en las filas sin culpable y salta siete que otra más dura cubre.

### Corregido
- Tres copias de la versión 2 mezcladas y pasadas por JPEG acusaban a un comprador que no participó. Ahora se
  informan como mezcla ambigua y no se acusa a nadie.

## H2 (2026-12-23), sin publicar

### Agregado
- Detección sin el original, con uno o varios contenidos candidatos (`traze detect --contenido`).
- Resistencia a rotación, volteo, escala anisótropa y recortes de hasta 75 %, con y sin el original.
- Formato de carga v2 con plantilla de sincronización. `traze embed` imprime el identificador de contenido.
- Benchmark en los dos modos, con error de geometría y filas de geometría continua, contenido equivocado,
  plantilla ajena y registro forzado a fallar.

### Cambiado
- Se marca con la versión 2. Las copias de la versión 1 se siguen detectando, solo con el original.
- El umbral informado pasa de 6,86 a 6,97 σ.
- La corrida rápida del benchmark usa 200 pruebas por fila y 1.000 en las que 200 no deciden.

### Corregido
- Recorte con escala en degradados fallaba con el original. La fila pasa de 98,34 % a 100,00 %.

## H1 (2026-12-23), sin publicar

### Agregado
- Marca invisible por comprador en imágenes y detección con el original tras recorte, escala, JPEG y sus
  combinaciones.
- Formato de carga v1 con versión del algoritmo, identificador de llave y contenido.
- CLI `traze embed` y `traze detect`, con llaves anteriores y límites de entrada.
- Benchmark con metas exigidas en la CI, tabla de tamaños reales y puntaje de inocentes.
- Arnés de propiedades y pruebas doradas.

### Cambiado
- La derivación de semillas usa HMAC-SHA256.
- El código corrector pasa de RM(1,9) a [512, 10, 240], sin palabras complementarias.
- El puntaje tiene un máximo de 22,6 σ y una cota demostrable de acusación falsa.

### Corregido
- Un registro corrido 4 píxeles acusaba a otro comprador.
- Una copia comparada con otro original del mismo cliente acusaba.
- El puntaje se inflaba con pocas posiciones observadas.

### Seguridad
- La CLI rechaza llaves que otros usuarios puedan leer.
- Los límites de tamaño se comprueban antes de decodificar.
