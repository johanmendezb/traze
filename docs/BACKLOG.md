# Backlog por épicas

Cada épica dice qué entra, qué no entra y en qué hito del [roadmap](ROADMAP.md) se cierra.
Los ítems se marcan `[x]` al terminar.

## E0. Base del repositorio (H0)

**Entra:**
- [x] Workspace con seis crates y esqueleto de tipos y firmas.
- [x] Licencia MIT, README, decisiones, roadmap, backlog, formato del benchmark.
- [x] Generador pseudoaleatorio propio con pruebas.
- [x] CI de GitHub Actions (fmt, clippy, test).
- [x] Instalar el toolchain de Rust y ver la primera compilación verde (cargo 1.100.1, 2026-12-23).
- [x] Primer commit y repositorio público con el nombre definitivo (Traze).

**No entra:** lógica de marca, medios, benchmark corriendo.

## E1. Embebedor (H1, H2, H3, H6)

**Entra:**
- YCbCr ida y vuelta; DCT 8x8 ortonormal con pruebas de propiedades.
- Máscara perceptual por textura y luminancia.
- Espectro ensanchado en frecuencias medias, mosaico periódico de la carga.
- Código corrector propio con decodificación suave (DEC-007).
- Derivación de semillas por llave de cliente y contenido (DEC-011).
- PSNR y SSIM propios.
- Plantilla en la DFT (H2). Palabra de Tardos como carga (H3).
- Tres capas en una pasada: visible, invisible y metadatos (H6).
- Optimización hasta <300 ms para 12 MP en un núcleo.

**No entra:** marcar Cb y Cr, marcas en el dominio de ondículas, aprendizaje automático, HEIC.

## E2. Detector y acusación (H1, H2, H3)

**Entra:**
- Modo informado: correlación de fase y realineación (H1).
- Modo ciego: FFT 2D, log-polar, búsqueda de escala y rotación, traslación por autocorrelación (H2).
- Correlación suave por posición y decodificación para copia única (H1).
- Tardos simétrico de ~600 bits, puntaje y umbral calibrado con semillas separadas (H3).
- Respuesta: tokens acusados con puntaje en σ y margen.

**No entra:** acusar a más de 3 coludidos con la garantía de error, búsqueda sobre llaves de otros
clientes, guardar originales (los guarda la plataforma).

## E3. Ataques (H1 a H6)

**Entra:**
- H1: recorte, escala (remuestreo propio), JPEG.
- H2: rotación, recorte asimétrico, combinaciones.
- H3: mezclas de 2 y 3 copias por promedio y por regiones.
- H4: cuadros perdidos, cambio de ritmo, JPEG por cuadro, recorte de duración.
- H5: perfil de mensajería, captura de pantalla (perspectiva, moiré, gamma), quitar visible y
  metadatos, AV1 con rav1e detrás de la feature `av1`.
- H6: códec propio entre cuadros (movimiento por bloques más residuo DCT cuantizado).

**No entra:** ataques que estiman y restan la huella, un binario que aplique ataques a archivos
arbitrarios, cualquier cosa pensada para quitar marcas (DEC-002).

## E4. Benchmark (H1 en adelante)

**Entra:**
- Binario `traze-bench` con el formato de [BENCHMARK.md](BENCHMARK.md).
- Generador sintético de escenas (`traze-synth`) y de video (H4).
- Corrida rápida y completa, CSV y tabla legible con diferencia contra la versión anterior.
- `--exigir-metas` en la CI desde H1.

**No entra:** medios reales, comparación contra productos de terceros, gráficos interactivos.

## E5. CLI (H1 mínima, H6 completa)

**Entra:** `traze embed` y `traze detect` sobre archivos de imagen y carpetas de cuadros o Y4M;
llave leída de archivo o variable de entorno; salida legible y JSON.

**No entra:** llaves como argumento, conversión de MP4 o MOV, interfaz gráfica.

## E6. Servicio HTTP (H6)

**Entra:** axum, `POST /v1/embed` y `POST /v1/detect`, autenticación por cliente con su llave,
`GET /salud`, límites de tamaño, contenedor pequeño, pruebas de que un cliente no detecta con la
llave de otro.

**No entra:** panel web, almacenamiento de originales o de tokens, mapeo de token a persona,
integraciones con productos concretos (se hacen como clientes externos, fuera de este repositorio).

## E7. Video (H4, H5, H6)

**Entra:** Y4M 4:2:0 de 8 bits y secuencias PNG con código propio, reparto temporal de la palabra,
resincronización de cuadros por rasgos, meta de velocidad 1080p en tiempo real.

**No entra:** audio, contenedores MP4 o MOV, Y4M de 10 bits (posible después), HEIC.
