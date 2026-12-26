# Registro de riesgos técnicos

Probabilidad e impacto en escala Baja, Media, Alta. Cada riesgo tiene una señal temprana que se mira
en el benchmark o en la bitácora, y una mitigación. Se revisa al cerrar cada hito: los riesgos
materializados se anotan con fecha y lo que se hizo. Los IDs son fijos.

| ID | Riesgo | Hito | Prob. | Impacto | Señal temprana | Mitigación |
|---|---|---|---|---|---|---|
| R-01 | JPEG calidad 50 destruye las frecuencias medias y la fila no llega a 95 % | H1 | Alta | Alto | Mapa de supervivencia de E8-T004 con menos de 6 posiciones útiles a calidad 50 | Elegir la banda con la medición; más repetición del mosaico; decodificación suave; subir α solo en zonas texturadas sin bajar PSNR de 40 dB |
| R-02 | Patrón visible en zonas planas o degradados | H1 | Media | Alto | PSNR de la escena plana <42 dB o SSIM local <0,98 en mapas | Atenuación en bloques planos (E1-T011), suavizado de máscara, revisión visual de recortes ampliados en la bitácora |
| R-03 | Picos de la plantilla confundidos con estructura periódica de la escena | H2 | Media | Alto | Falsos picos en escenas de textura fina | Blanqueo espectral antes de buscar, posiciones sembradas por llave, verificación con la carga decodificada |
| R-04 | La plantilla se ve en zonas planas | H2 | Media | Medio | PSNR baja más de 0,5 dB al agregar plantilla | Plantilla en la corona media, enmascarada, presupuesto compartido con la huella |
| R-05 | 12 MP no baja de 300 ms en un núcleo | H1 | Media | Alto | Presupuesto por etapa (E10-T004) excedido en cualquier etapa | DCT rápida, fusión de pasadas, SIMD con camino escalar, máscara en resolución de bloque |
| R-06 | Falsos positivos en archivos limpios por encima de 0,1 % | H1, H3 | Media | Alto | Media o varianza de la salida suave en limpios fuera de 0 ± 0,02 y 1 ± 0,05 | Normalización bajo hipótesis nula, Bonferroni por hipótesis de alineación, prueba con 1 millón de limpios en H7 |
| R-07 | Búsqueda ciega demasiado lenta | H2 | Media | Medio | Detección ciega 12 MP >2 s | Bajar resolución para la búsqueda, refinar solo alrededor del máximo |
| R-08 | Salida suave degradada rompe la normalidad del puntaje de Tardos y el umbral teórico deja pasar inocentes | H3 | Alta | Alto | Cola de inocentes más pesada que la gaussiana en E8-T011 | Umbral empírico calibrado con semillas separadas; recorte de valores extremos de la salida suave; documentar diferencia con 4,75σ |
| R-09 | Umbral sobreajustado a las escenas de calibración | H3 | Media | Alto | Falsas en medición mayores que en calibración | Semillas disjuntas (DEC-009), validación cruzada por tipo de escena |
| R-10 | Mezcla por regiones deja la evidencia de un solo coludido demasiado débil | H3 | Media | Medio | Margen mediano <1σ en la fila | El mosaico repite la palabra en cada región; acumular por región antes de puntuar |
| R-11 | Remuestreo propio con sesgo que favorece al detector frente a remuestreadores reales | H1 | Media | Medio | Resultados muy distintos entre bicúbico y Lanczos | Medir con dos remuestreadores distintos del usado por el detector |
| R-12 | Cortes de escena rompen la sincronía de cuadros | H4 | Media | Medio | Emparejamiento <98 % en clips con cortes | Programación dinámica con penalización de salto; segmentos alineados a cortes |
| R-13 | Aliasing del log-polar degrada la rotación | H2 | Media | Medio | Error de rotación p99 >0,2° | Filtro antes de remuestrear, resolución elegida en E8-T009 |
| R-14 | 1080p no llega a 30 cuadros por segundo en un núcleo | H4 | Media | Medio | Embebido de un cuadro 1080p >33 ms | Máscara temporal reutilizada entre cuadros, SIMD, paralelismo cuando hay núcleos |
| R-15 | Lector Y4M o decodificadores de entrada con pánico o reserva sin límite | H4, H6 | Media | Alto | Cualquier fallo del fuzzing | Límites antes de reservar (DEC-024), fuzzing nocturno, regresión de cada fallo |
| R-16 | Captura de pantalla imposible con la meta de 95 % | H5 | Alta | Alto | Fila bajo 80 % en la primera medición | Corrección de perspectiva por plantilla, más redundancia; si no llega, la fila queda marcada con la causa, la meta no se baja |
| R-17 | Simulador de pantalla poco realista da números optimistas | H5 | Media | Alto | Espectro de moiré sin las bandas esperadas | Parámetros justificados con literatura en E8-T013, varios niveles de severidad |
| R-18 | rav1e alarga la CI | H5 | Alta | Bajo | CI de PR >15 min | Feature `av1` solo en la corrida semanal y al etiquetar |
| R-19 | Códec propio demasiado débil o demasiado fuerte para ser un ataque útil | H6 | Media | Medio | PSNR del códec fuera de 28 a 40 dB | Calidades calibradas por PSNR objetivo |
| R-20 | Las tres capas se estorban (la visible cambia la máscara) | H6 | Media | Medio | Fila de tres capas peor que la de una capa | Máscara calculada después de la visible; banda visible excluida de la plantilla |
| R-21 | Fuga entre clientes en el servicio | H6 | Baja | Alto | Cualquier estado compartido sin cliente en la clave | Revisión de estado global, prueba concurrente de dos clientes |
| R-22 | DoS por archivos gigantes o bombas de descompresión | H6, H7 | Alta | Alto | Memoria del servicio crece con una sola petición | Límites antes de decodificar, límite de cuerpo, concurrencia acotada, tiempo máximo |
| R-23 | Adversario con varias copias estima y resta la huella | H7 | Media | Alto | Experimento cerrado de H7 con aciertos <95 % | Tardos y llave secreta por contenido; se documenta el límite; no se publica el método de estimación |
| R-24 | Vulnerabilidad en una dependencia | todos | Media | Medio | Aviso de cargo-audit | Dependencias mínimas (DEC-001), cargo-deny y cargo-audit en cada PR |
| R-25 | API congelada en v1.0 demasiado pronto | H8 | Media | Medio | Más de 3 cambios de API pública entre H6 y H7 | Congelar solo lo usado por CLI y servicio; el resto `pub(crate)` |
| R-26 | La marca se presenta como prueba infalible | H8 | Media | Alto | Documentación o respuesta sin la cota de error | Campo de probabilidad de falsa acusación en la respuesta; documento de límites de la prueba |
| R-27 | Resultados no reproducibles entre máquinas por flotantes y SIMD | H1, H7 | Media | Alto | Doradas distintas entre x86_64 y aarch64 | Doradas sobre el camino escalar; tolerancia documentada para el SIMD |
| R-28 | Benchmark completo demasiado lento para correr al cerrar cada hito | H3 en adelante | Media | Medio | Corrida completa >2 h | Paralelismo por prueba, corrida completa semanal en la CI |
| R-29 | Una coalición de dos con copias de formato 1 o 2 fabrica una acusación falsa, porque el código es público | H5, H8 | Cerrado | Alto | Una acusación con formato 1 o 2 | Cerrado el 2026-12-25: el detector ya no los lee (DEC-029) y una prueba repite el ataque de dos compradores con 0 acusaciones |
| R-30 | La compresión fuerte de video borra la huella | H5, H6 | Alta | Alto | Fila de AV1 en calidad baja fuera de meta | Sin mitigación probada. Se documenta el límite |

## Revisión al cerrar H1 (2026-12-23)

- **R-01**: no se materializó. JPEG 50 da 100 % de aciertos gracias al reparto concentrado.
- **R-02**: escena plana en 47,53 dB y SSIM 0,9837. Falta la revisión visual de recortes ampliados.
- **R-05**: cubierto. 12 MP en 20 ms en un hilo.
- **R-06**: se materializó por otra vía. Las falsas venían del código con complementos, del contenido fijo
  en la derivación y del sigma mal normalizado. Corregido y medido.
- **R-11**: era real. El ataque de escala ya no usa el remuestreo del detector.
- **R-27**: cubierto para las doradas con matemática propia. JPEG queda fuera de ellas.

## Revisión al cerrar H2 (2026-12-23)

- **R-03**: apareció en el prototipo con texturas finas. Cubierto con el blanqueo y la suma de 250 picos.
- **R-04**: no se materializó. La plantilla usa los mismos coeficientes que la huella y el PSNR medio
  sigue en 45,65 dB. Falta la revisión visual, igual que en R-02.
- **R-07**: cubierto. Una detección ciega de 12 MP toma 319 ms en el peor caso medido.
- **R-13**: cubierto. Rotación p99 de 0,108° gracias al ajuste afín posterior al log-polar.
- **R-11**: la rotación del ataque usa un remuestreo distinto al del detector.
- **R-16**: sube la preocupación. Reducir y comprimir a la vez rompe el modo ciego, y pantalla y mensajería
  hacen las dos cosas.
- **R-23**: la plantilla se repite en todos los archivos de una llave. Quien junte muchos podría estimarla
  y estorbar el modo ciego. No le permite acusar a otro comprador. Medirlo en H7.

## Revisión al cerrar H3 (2026-12-24)

- **R-06**: se materializó en el formato 2. Tres copias mezcladas y pasadas por JPEG 75 acusaban a un inocente
  en 106 de 600 pruebas. Corregido con la regla de mezcla ambigua: 0 de 600. En la tabla de H3, 0 falsas.
- **R-08**: no se materializó. Los inocentes tienen media 0,000 y varianza 1,000 también en mezclas.
- **R-09**: no se materializó. El umbral sale de una cota, no de un ajuste. El peor inocente fue 5,93 σ en
  calibración y 6,54 σ en medición, con más del triple de detecciones, bajo el umbral de 6,69 σ.
- **R-10**: cubierto en la fila de tres copias por regiones, con margen mediano de 2,5 σ. Con cuatro copias la
  detección ciega baja a 79,50 %.
- **R-23**: Tardos no lo resuelve. Sigue para H7.
- **R-28**: se materializó en parte. La corrida completa tarda 78 min y los tamaños reales 143 min, que pasa la
  señal de 2 h. La corrida semanal en la CI no existe todavía. La rápida llegó a 22 min en GitHub y bajó a 10 min 21 s.

## Revisión al cerrar H4 (2026-12-24)

- **R-12**: no afecta al modo ciego, que no usa el orden de los cuadros. Con el original, la sincronía aguanta
  cortes permutados. La cifra de cada fila está en la [nota de H4](notas/H4.md).
- **R-14**: no se materializó. Marcar 1080p va muy por encima de 30 cuadros por segundo en un núcleo.
- **R-15**: cubierto para Y4M con 1 millón de entradas mutadas sin fallos. Faltan los decodificadores de H6.
- **R-23**: es más grave en video. Un solo clip da cientos de cuadros con la misma huella, y promediar 100 la estima
  con correlación 0,78. No se probó restarla. Repartir la palabra no lo evitaba. Sigue para H7.
- **R-28**: la corrida completa de video también pasa de 2 h. La CI se separó en trabajos paralelos y su
  tiempo en GitHub falta comprobarlo.
- **Cuadros parecidos entre sí**: tratarlos como evidencia independiente acusa a inocentes. Cubierto con una
  sola normalización por la energía de la suma (DEC-008).
- **Códecs reales**: no se ha probado H.264 ni AV1, que quitan detalle de otra forma que el JPEG por cuadro. Tampoco
  zoom ni recorte que cambien durante el clip. Queda para H5 y H6.

## Revisión parcial de H5 (2026-12-26)

El hito sigue abierto. Cifras en la [nota de H5](notas/H5.md).

- **R-06**: no se materializó, pero el margen es corto. En pantalla y mensajería el peor inocente fue 6,64 σ con umbral de
  6,78 σ.
- **R-07**: sin medir. Falta la velocidad.
- **R-16**: no se materializó en la simulación. Las filas de captura dan 100,00 % a ciegas.
- **R-17**: sigue abierto. No hay fotos reales.
- **R-18**: AV1 va en un trabajo aparte de la CI. Falta comprobar su tiempo en GitHub.
- **R-30**: se materializó. Con cuantizador 180 de rav1e el acierto es 11,70 % a ciegas y 22,33 % con el original, con 0
  falsas. H.264 no se ha probado.

