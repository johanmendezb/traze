# Decisiones de arquitectura

Cada decisión tiene número fijo. Si una se cambia, se agrega una ampliación con fecha debajo; no se
borra lo anterior. Las marcadas "del plan" vienen de PLAN.md y solo cambian si el dueño lo pide.

## DEC-001. Rust puro y dependencias mínimas (del plan)

Solo cuatro crates externos con propósito: `image` (PNG, JPEG y WebP), `clap` (CLI), `axum` (servicio
HTTP) y `rav1e` (solo como ataque). `tokio` entra como requisito de axum y solo en `traze-service`.
DCT, FFT, log-polar, máscara, código corrector, Tardos, resincronización, Y4M, códec de ataque,
generador pseudoaleatorio y pruebas de propiedades se escriben a mano. Sin ffmpeg ni binarios del
sistema.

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

## DEC-006. Resincronización: ciega e informada (del plan)

- Ciega: plantilla de picos en la magnitud de la DFT, sembrada por la llave. La magnitud de la DFT no
  depende de la traslación; en log-polar (Fourier-Mellin) escala y rotación son traslaciones que se
  encuentran por correlación. La traslación sale de la autocorrelación del mosaico.
- Informada: correlación de fase contra el original que guarda la plataforma.
- Video: cada cuadro sospechoso se empareja con uno del original por rasgos.

## DEC-007. Carga, código corrector y decodificación suave

La detección no decide bits: produce una correlación con signo por posición. Esa salida suave
alimenta tanto el código corrector (copia única) como el puntaje de Tardos (mezclas). El código
corrector exacto se elige en la sesión 1 con medición, escrito a mano, y se registra aquí como
ampliación.

## DEC-008. Acusación con Tardos simétrico (del plan)

Unos 600 bits para 1.000 compradores, hasta 3 coludidos y error de 1e-3. Probabilidades por posición
con distribución arcoseno recortada y puntaje simétrico, que suma evidencia también de las posiciones
en 0. Umbral de partida unos 4,75σ sobre la distribución de inocentes, ajustado con datos.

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
