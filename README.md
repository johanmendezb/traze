# Traze

Motor de marca de agua invisible por comprador y rastreo de filtraciones, para imágenes y video.

Cuando una plataforma de contenido pago entrega un archivo, Traze produce una copia distinta para
cada comprador. Cada copia lleva una huella invisible que resiste la colusión. Si una copia se
filtra, el detector recibe el archivo (aunque esté recortado, reescalado, recomprimido o mezclado
con otras copias) y devuelve qué comprador la recibió, con su nivel de confianza y una probabilidad
acotada de acusar a un inocente.

Licencia MIT.

## Reglas del proyecto

- Todo es trabajo propio. Nada de código, datos, medios, esquemas ni configuración de otros productos.
- Sin librerías de marca de agua. El embebedor, el detector y los ataques se escriben a mano.
- Solo medios sintéticos, generados por el propio repositorio (`traze-synth`). Nunca medios reales.
- Rust puro, sin binarios del sistema y sin ffmpeg. El video entra y sale como cuadros Y4M o PNG.
- El objetivo no es quitar marcas. Los ataques existen solo para medir.
- El núcleo es una librería con su CLI. El servicio HTTP es una capa delgada encima.
- Sin secretos en el repositorio. Las llaves de cliente viven fuera de él.

## Metas

Con 1.000 compradores por archivo y al menos 10.000 pruebas por ataque:

| Meta | Valor |
|---|---|
| Aciertos en ataques de una sola copia | al menos 95 % |
| Acusaciones falsas (incluidos archivos limpios) | como máximo 0,1 % |
| Mezclas de 2 y 3 copias con un coludido real identificado | al menos 80 % |
| Invisibilidad | PSNR de al menos 40 dB y SSIM de al menos 0,98 |
| Velocidad | imagen de 12 MP en menos de 300 ms en un núcleo; video 1080p más rápido que tiempo real |

## Estructura

```
crates/
  core/      librería: color, DCT, FFT, máscara, espectro ensanchado, código corrector,
             plantilla de Fourier, log-polar, registro, Tardos, tres capas, Y4M
  synth/     medios sintéticos con semilla fija
  attacks/   suite de ataques (rav1e solo con la feature `av1`)
  bench/     benchmark reproducible, falla si una fila queda bajo su meta
  fuzz-propio/  fuzzing de los lectores de entrada
  cli/       binario `traze` (embed, detect, keygen, inspect)
  service/   servicio HTTP delgado con axum (embed y detect, llaves por cliente)
docs/
  ESTADO.md                    dónde va el proyecto y cómo retomar
  ROADMAP.md                   hitos H0 a H8 con criterios de salida y tabla por ataque
  BACKLOG.md                   épicas, historias y tareas con criterio de terminado
  RIESGOS.md                   registro de riesgos técnicos con señal y mitigación
  DEFINICION-DE-TERMINADO.md   qué significa terminado por tarea, historia e hito
  BENCHMARK.md                 formato de la tabla, semillas y reglas de medición
  DECISIONES.md                arquitectura y decisiones
  guias/                       integración y operación del servicio HTTP
  seguridad/                   modelo de amenazas y dependencias
  investigacion/               bitácora de experimentos
  notas/                       cierre de cada hito, con lo que falló
PLAN.md           plan original aprobado
```

## Uso

Para integrar el servicio HTTP, ver la [guía de integración](docs/guias/INTEGRACION.md).

Se compila con Rust 1.88 o posterior.

```
cargo test --workspace
cargo run -p traze-cli -- keygen /ruta/fuera/del/repo
cargo run --release -p traze-bench -- --semilla 20261213
cargo run -p traze-cli -- embed entrada.png salida.png --token 37 --llave /ruta/fuera/del/repo
cargo run -p traze-cli -- detect copia.jpg --original entrada.png --llave /ruta/fuera/del/repo
cargo run -p traze-cli -- detect copia.jpg --contenido HEX --llave /ruta/fuera/del/repo
cargo run --release -p traze-cli -- embed clip.y4m salida.y4m --token 37 --llave /ruta/fuera/del/repo
cargo run --release -p traze-cli -- detect copia.y4m --original clip.y4m --llave /ruta/fuera/del/repo
cargo run --release -p traze-bench -- --video
cargo run --release -p traze-bench -- --pantalla
cargo run --release -p traze-bench --features av1 -- --av1
```

Hoy funciona sobre imágenes y video: marcar, y detectar tras recorte, escala, rotación, volteo y JPEG. También tras reducir
y comprimir a la vez, como hace una red de mensajería, y en una foto de pantalla **simulada**. Falta probar con fotos
reales. Si se mezclan 2 o 3 copias, identifica al menos a uno de los compradores que las aportaron.

Se puede detectar con el original o sin él. Sin el original hace falta el identificador de contenido que imprime
`embed`, o una lista de candidatos repitiendo `--contenido`. El resto llega por hitos.

El video entra como Y4M 4:2:0 de 8 bits o como una carpeta de cuadros PNG numerados. Resiste cuadros perdidos o en
otro orden, cambios de ritmo, JPEG por cuadro, recorte y escala. Con AV1 resiste una compresión media. Si el video queda
muy comprimido la huella desaparece y no se acusa a nadie. No se ha probado con H.264.

Qué puede hacer un atacante y qué no está en el [modelo de amenazas](docs/seguridad/MODELO-DE-AMENAZAS.md).
