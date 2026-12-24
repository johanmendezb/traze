# Prototipo de Tardos sobre salida suave (E8-T010, E8-T011)

Pregunta: ¿bastan 600 posiciones para hallar a un coludido entre 1.000 compradores con el ruido que deja la
imagen, y cómo hay que puntuar?

Hipótesis: el puntaje simétrico sobre la correlación sin decidir aprovecha los valores intermedios de una
mezcla. El umbral teórico de 4,75 σ alcanza.

Método: `cargo run --release -p traze-bench --example prototipo_tardos -- 300`. Sin imagen: palabras de
Tardos, mezcla por posición y ruido gaussiano. La relación entre señal y ruido es la que se midió en H2:
correlación de 0,89 sin ataque, 0,67 en escala con JPEG y 0,53 en recorte de 75 %. 300 pruebas por celda y
umbral de 6,59 σ. Después, `--example prototipo_mezclas -- 600` con la cadena completa.

Semilla: solo la de calibración.

## Resultado sin imagen

### Longitud

Recorte de la arcoseno en 0,2, puntaje simétrico, porcentaje de pruebas con un coludido hallado:

| Posiciones | Regiones, 3 copias, sin ataque | Promedio, 2 copias, recorte 75 % | Ponderada, recorte 75 % |
|---|---|---|---|
| 400 | 42,3 % | 35,0 % | 68,3 % |
| 512 | 80,0 % | 43,7 % | 80,7 % |
| **600** | 94,7 % | 48,3 % | 76,3 % |
| 800 | 99,7 % | 61,0 % | 83,3 % |

La fila que decide es la de tres copias por regiones, el peor reparto posible: una sola copia por posición y
partes iguales. 600 pasa de 80 % y 400 no. Se queda en 600, como dice el plan. 800 da más margen y no hace
falta.

### Recorte de la arcoseno

600 posiciones, mediana del mejor coludido en σ:

| Recorte | Copia única, recorte 75 % | Promedio de 3, sin ataque | Regiones de 3, sin ataque |
|---|---|---|---|
| 0,01 | 8,7 | 6,7 | 6,0 |
| 0,1 | 10,5 | 8,5 | 7,0 |
| 0,2 | 11,4 | 9,6 | 7,4 |
| **0,3** | 12,0 | 10,3 | 7,7 |
| sin sesgo, todo en 1/2 | 12,3 | 11,0 | 8,0 |

El sesgo protege contra mezclas que eligen un símbolo a propósito, como el de la minoría. Con 600 posiciones
y este ruido ningún recorte las resiste: 0,01 llega a 11,7 % contra la minoría y los demás a 1 % o menos. A
cambio, todo sesgo cuesta margen en la copia única, que es el caso común. Queda 0,3.

### Cómo puntuar

| Puntaje | Promedio de 3 | Regiones de 2 | Regiones de 3 |
|---|---|---|---|
| Simétrico, lineal en la correlación | 100 % | 100 % | 98,0 % |
| El mismo con cota demostrable | 100 % | 100 % | 96,3 % |
| Cociente de verosimilitudes con modelo de promedio | 99,3 % | 0,0 % | 0,0 % |

Recorte en 0,3, sin ataque. El cociente de verosimilitudes gana hasta 5 σ en copia única y se derrumba si la
mezcla no es la que supone. Se descartó. La cota demostrable cuesta cerca de 2 % del puntaje y vale con
cualquier mezcla, así que es la que se usa.

### Cola de los inocentes

El puntaje de un inocente no depende de la mezcla: su palabra no está en la imagen y, dadas las
probabilidades del código, es independiente de las correlaciones. La normalidad no se rompe con la salida
degradada (R-08). El inocente más alto de cada celda quedó entre 4,1 y 5,1 σ con 300.000 puntajes.

El 4,75 del plan supone un archivo y una sola geometría. El detector prueba miles, y con 4,75 un inocente
pasaría.

## Resultado con imagen, fuera de la tabla

600 pruebas por fila en 256x256. Aciertos es hallar a un coludido real sin acusar a ningún inocente. En la
última columna va el promedio de coludidos hallados.

| Copias | Mezcla | Ataque | Ciego: aciertos | Ciego: hallados | Informado: aciertos | Informado: hallados |
|---|---|---|---|---|---|---|
| 3 | regiones | JPEG 75 | 99,67 % | 2,71 | 100,00 % | 2,97 |
| 3 | promedio | JPEG 50 | 100,00 % | 3,00 | 100,00 % | 3,00 |
| 3 | promedio | escala 0,75× | 100,00 % | 3,00 | 100,00 % | 3,00 |
| 3 | regiones | escala 0,75× | 99,67 % | 2,74 | 100,00 % | 2,98 |
| 2 | promedio | escala 0,75× y JPEG 75 | 97,17 % | 1,91 | 99,83 % | 2,00 |
| 3 | promedio | escala 0,75× y JPEG 75 | 49,00 % | 1,09 | 84,50 % | 2,37 |
| 2 | promedio | recorte 50 % | 100,00 % | 2,00 | 100,00 % | 2,00 |
| 3 | promedio | recorte 50 % | 100,00 % | 2,99 | 100,00 % | 3,00 |
| 2 | regiones | recorte 50 % | 100,00 % | 1,75 | 100,00 % | 1,90 |
| 3 | regiones | recorte 50 % | 90,17 % | 1,42 | 93,67 % | 1,80 |
| 2 | promedio | recorte 75 % | 97,67 % | 1,91 | 99,83 % | 2,00 |
| 3 | promedio | recorte 75 % | 42,33 % | 1,09 | 59,33 % | 1,71 |
| 4 | promedio | sin ataque | 100,00 % | 3,92 | 100,00 % | 4,00 |
| 5 | promedio | sin ataque | 98,67 % | 4,11 | 100,00 % | 4,88 |
| 8 | promedio | sin ataque | 52,17 % | 1,49 | 87,50 % | 2,74 |
| 4 | regiones | sin ataque | 79,50 % | 1,63 | 88,83 % | 2,29 |
| 5 | regiones | sin ataque | 43,83 % | 0,67 | 60,00 % | 1,51 |
| 8 | regiones | sin ataque | 1,17 % | 0,01 | 13,67 % | 0,26 |

0 inocentes acusados en todas las filas de la versión 3.

## Defecto hallado en el formato 2

Al promediar tres copias de la versión 2 y pasarlas por JPEG 75, el detector acusaba además a un cuarto
comprador que no participó: 106 de 600 pruebas en ciego y 25 de 600 con el original. No es ruido. El código
corrector es casi lineal y el producto de tres palabras es otra palabra. JPEG borra las posiciones donde
las copias no coinciden, y lo que queda se parece por igual a los cuatro.

Desde H3, tres o más palabras con señal en un formato anterior se informan como mezcla ambigua y no se acusa a
nadie. Con esa regla, 0 de 600 en los dos modos. El costo es que una mezcla de tres copias del formato 2 ya no
señala a nadie, ni siquiera sin JPEG. Las palabras de Tardos son sorteos independientes y no tienen esa
estructura.

## Decisión

600 posiciones, arcoseno recortada en 0,3, puntaje simétrico con cota demostrable, búsqueda sucesiva de hasta
tres coludidos y regla de mezcla ambigua para las versiones 1 y 2 (DEC-008, ampliada).

Queda sin cubrir: tres copias reducidas y además comprimidas, tres copias con recorte de 75 %, y coaliciones
de cuatro o más por regiones. No se probó decodificación conjunta de parejas ni de tríos: la búsqueda
sucesiva ya halla a casi todos y suma pocas hipótesis.
