# Estado y arranque

Lee esto primero en cada sesión nueva, luego [ROADMAP.md](ROADMAP.md) y [BACKLOG.md](BACKLOG.md).

## Dónde va (2026-12-26)

- H0 a H4 cerrados en la rama `desarrollo` y en GitHub, con la CI de H4 en verde en 8 min 11 s. H5 abierto: falta repetir la medición de imagen y medir la velocidad.
- **Video (H4)**: se marca y se detecta en Y4M 4:2:0 de 8 bits y en carpetas PNG. La palabra va completa en cada cuadro.
  20 filas en meta y 0 falsas, con 10.000 pruebas a ciegas, 3.000 con el original y 3.000 sin culpable. Umbral 6,64 σ,
  peor inocente 6,01 σ. En 1080p, 859 cuadros por segundo en un núcleo sin contar el SHA-256. No se ha probado con
  H.264 ni otro códec real.
- Se puede marcar una imagen y detectar al comprador con el original o sin él, tras recorte, escala,
  rotación, volteo, JPEG y varias combinaciones. Sin el original hace falta el identificador de contenido
  o una lista de candidatos (DEC-028).
- Si se mezclan 2 o 3 copias, se identifica al menos a un coludido real. Quien aporta 10 % de la mezcla casi
  nunca se identifica.
- Benchmark completo de imagen en H3 (10.000 pruebas por fila y modo, semilla 20261213): 48 filas en meta y 0 falsas. La
  peor es escala con JPEG en ciego, 99,04 % de aciertos. PSNR medio 45,65 dB, SSIM medio 0,9866. En 12 MP,
  marcar toma 16 ms y detectar a ciegas entre 22 y 334 ms, en un hilo.
- Umbral en imagen de 6,69 σ a ciegas y 7,03 σ con el original. Peor inocente visto, 6,54 σ.
- Tamaños reales medidos aparte: 1080x1350 con 2.000 pruebas por fila y 4000x3000 con 120.
- En `desarrollo` se marca con el formato de carga v4 y se leen la v4 y la v3. La v1 y la v2 están retiradas (DEC-029).
- Verificado con fmt, clippy, `cargo test --workspace` y `traze-bench --exigir-metas` rápido, de imagen y de video. Las doradas pasan
  en macOS ARM y en Linux x86-64.
- Repositorio: github.com/johanmendezb/traze.

## H5: qué falta

Detalle y cifras en la [nota de H5](notas/H5.md) y la tabla del [ROADMAP](ROADMAP.md).

Medido: pantalla y mensajería y video con 10.000 pruebas a ciegas, AV1 con 1.000, tamaños reales con 2.000 y 120. 0 falsas.
AV1 en calidad baja queda fuera de meta (11,70 % a ciegas) y se queda marcada.

- [x] Ataques nuevos, modelo de amenazas y retiro de la lectura de los formatos 1 y 2 (DEC-029).
- [x] Corridas de pantalla, tamaños, video y AV1.
- [x] Tabla del ROADMAP, nota de H5, riesgos y cambios.
- [ ] Repetir la corrida completa de imagen con el arreglo del horizonte y completar la sección de la nota.
- [ ] Comprobar que el retiro de formatos no cambia los resultados: mismas semillas, 300 pruebas por fila.
- [ ] Velocidad, sola y con el equipo libre.
- [ ] CI de H5 en verde en GitHub, con cada trabajo bajo 10 min.

## Qué sigue, en orden

1. Terminar la comprobación y la corrida de imagen, y medir la velocidad.
2. Fusionar la rama `h6` en `desarrollo`, con la CI en verde.
3. Cerrar H6.
4. Medir video con H.264 antes de prometer nada sobre redes. Prototipos de E8 que H1 dejó abiertos.

## Lecciones

- Un puntaje alto no es evidencia si no se midió sobre inocentes: probar siempre llave equivocada,
  original equivocado y registro forzado a fallar.
- 256x256 esconde fallos de registro. Todo cambio ahí se prueba también con `--tamanos`.
- Los valores redondos de una tabla pueden caer en la rejilla de búsqueda. Probar también con geometría
  continua al azar.
- La geometría ciega se elige solo con la plantilla. Si se elige mirando la carga, el umbral deja de valer.
- Una perspectiva rara puede sacar al detector de la copia. Ese error solo salió en la corrida completa de imagen.
- Las pruebas de `core` van optimizadas (`[profile.test]`); sin eso tardan más de un minuto.
- Ajustar parámetros con `--calibracion`, nunca con la semilla de medición.
- Una mezcla puede fabricar la palabra de un inocente si el código es lineal. Todo formato nuevo se prueba con
  tres copias promediadas y JPEG antes de darlo por bueno.
- El umbral teórico de un código supone una sola prueba por archivo. Hay que contar cada geometría que se busca.
- Los cuadros de un clip no son evidencia independiente. Se suman las correlaciones y se normaliza una vez. Sumar
  puntajes por cuadro llegó a 23 σ en un inocente.
- Con 0 falsas hacen falta 3.000 pruebas para decir menos de 0,1 %. Muchas llaves sobre pocos clips no las reemplazan.
- La corrida completa de imagen tarda 78 min, los tamaños reales 143 min y video 130 min. Congelar el detector antes de lanzarlas.

## Reglas que no se olvidan

- Repositorio aislado: nada de código, nombres ni datos de otros proyectos del dueño.
- Sin secretos en archivos; llaves fuera del repositorio.
- Sin `git stash` pelado (commit WIP), sin `--force`, sin rayas largas, español neutro.
- Las decisiones marcadas "del plan" en [DECISIONES.md](DECISIONES.md) no cambian sin que el dueño
  lo pida.
