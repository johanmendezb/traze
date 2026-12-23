# Prototipo de la plantilla y del log-polar (E8-T008, E8-T009)

Pregunta: ¿se puede recuperar escala, giro y posición de una copia de 256x256 sin el original, y con
qué parámetros?

Hipótesis: una plantilla de picos en la magnitud de la DFT alcanza, y la fase sale de la
autocorrelación del mosaico (DEC-006).

Método: `cargo run --release -p traze-bench --example prototipo_geometria` (picos y resolución) y
`--example prototipo_ciego` (cadena completa con la carga). Escenas sintéticas, llave distinta por
prueba.

Semilla: solo la de calibración.

## Resultado

### Dónde poner los picos

La plantilla no se suma aparte. Uno de cada cuatro bloques de 8x8 deja de llevar carga y lleva signos
fijos que salen de la llave. El dibujo se repite cada 64 px, y por eso su espectro son picos en
múltiplos de 1/64 de ciclo por píxel. No gasta PSNR adicional y resiste lo mismo que la huella. El costo
es el 25 % de los bloques de la carga.

Relación entre los picos y el fondo ya blanqueado, copia sin ataque de 256x256:

| Degradado | Figuras | Plana | Ruido 1/f | Mezcla | Textura |
|---|---|---|---|---|---|
| 6,9 dB | 6,7 dB | 6,7 dB | 6,0 dB | 4,8 dB | 2,4 dB |

El criterio de E1-T026 pedía más de 6 dB. Textura y mezcla no llegan, y aun así se detectan: el
detector suma 250 picos y no necesita que cada uno se vea por separado.

### Parámetros

Cadena completa, 1.200 pruebas por celda, escala 0,75× con JPEG 75, que es la fila más difícil. Base:
97,17 %. Cambiando un parámetro a la vez:

| Parámetro | Valores y aciertos |
|---|---|
| Número de picos (base 250) | 200: 98,75 %; 400: 99,08 % |
| Borde suave de la ventana | 0,10: 98,58 %; 0,22: 96,92 % |
| Tope de la magnitud (base 6) | 4: 97,92 %; 9: 97,75 % |
| Candidatas (base 40) | 48: 98,08 % |
| Radio de energía | 5: 98,33 %; 8: 97,67 % |

Todas las diferencias caben en 2 puntos: el resultado no depende de un ajuste fino. Quedaron 250 picos,
360 ángulos (0,5° por paso en media vuelta), paso radial de 0,01 en logaritmo, ventana de hasta 340 px,
borde de 0,10 y radio de energía 5. No se comparó el radio de la corona ni la amplitud de la plantilla,
que es la misma de la huella.

### Resolución del log-polar

`prototipo_geometria 1200 256 <ángulos> <paso>`: solo la geometría, sin decodificar, 1.200 pruebas por
celda. Los tiempos se tomaron con todos los hilos ocupados y sirven para comparar entre filas.

| Ángulos | Paso radial | Escala 0,75× y JPEG 75 | Rotación 5° y recorte 25 % | Rotación 5°: p99 del giro | Tiempo |
|---|---|---|---|---|---|
| 90 | 0,010 | 95,17 % | 96,25 % | 69° | 52 a 75 ms |
| 180 | 0,010 | 97,17 % | 99,75 % | 0,083° | 52 a 64 ms |
| **360** | **0,010** | 97,67 % | 99,75 % | 0,080° | 75 a 88 ms |
| 720 | 0,010 | 97,33 % | 100,00 % | 0,080° | 140 a 162 ms |
| 360 | 0,005 | 97,75 % | 99,92 % | 0,081° | 122 a 139 ms |
| 360 | 0,020 | 95,42 % | 99,58 % | 0,083° | 53 a 64 ms |
| 360 | 0,040 | 91,83 % | 99,08 % | 0,086° | 40 a 54 ms |

Se queda 360 con 0,010. Más fino cuesta cerca del doble y no mejora de forma apreciable; más grueso
empieza a perder pruebas. El error del giro casi no depende de la rejilla: lo fija el ajuste afín.

### Cadena final en calibración

1.200 pruebas por fila en 256x256, 0 acusaciones falsas en todas:

| Fila | Aciertos |
|---|---|
| Recorte 75 % | 100,00 % |
| Escala 2× | 99,92 % |
| Rotación 5° y recorte 25 % | 99,67 % |
| Recorte 25 % y escala 0,75× | 99,42 % |
| Escala 0,75× y JPEG 75 | 98,92 % |

### Dónde se rompe

Ataques fuera de la tabla de H2, 600 pruebas en 256x256 y 60 en 1080x1080:

| Ataque | 256x256 | 1080x1080 |
|---|---|---|
| Rotación 5° y JPEG 75 | 99,83 % | 100,00 % |
| Rotación 20° | 99,50 % | 100,00 % |
| Recorte 75 % y JPEG 75 | 99,33 % | 100,00 % |
| Recorte 85 % | 100,00 % | 100,00 % |
| Escala 0,75× y JPEG 50 | 28,17 % | 53,33 % |
| Escala 0,5× y JPEG 75 | 17,00 % | 40,00 % |
| Escala 0,4× | 0,00 % | 1,67 % |
| Escala 0,3× | 0,00 % | 0,00 % |
| Escala 3× | 0,00 % | 0,00 % |

0 acusaciones falsas en todas. En los que se rompen, la copia vuelve sin culpable.

## Qué falló en el camino

1. **La autocorrelación no da la posición.** Dice cada cuánto se repite el mosaico, no en qué punto
   empieza, y en 256x256 cabe un solo mosaico. La posición sale de plegar la copia cada 64 px y
   compararla con la plantilla, más 16 posiciones posibles dentro del mosaico de 256 px.
2. **Texturas finas perdidas.** El borde de la ventana ensuciaba el espectro. Se arregló suavizándolo y
   blanqueando con una vecindad más chica.
3. **Escala 2×, 88 % en texturas.** La búsqueda no cubría copias ampliadas. Ahora trabaja sobre la copia
   y sobre su mitad.
4. **Figuras con escala y JPEG.** Quitar la tendencia con una media simple manchaba 8 px a cada lado de
   un borde. Ahora la media no cruza bordes.
5. **Pesar más las zonas quietas empeoró** el recorte de 75 % (98,9 % contra 100 %). Se descartó.

## Decisión

Plantilla por bloques piloto, formato de carga v2 (DEC-006 y DEC-015, ampliadas). Los parámetros quedan
congelados con esta calibración.
