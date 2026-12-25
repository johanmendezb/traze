# Modelo de amenazas

Alcance: la librería, la CLI, el formato de carga y el servicio HTTP. Todo el documento se vuelve a revisar en H7
(E11-T003).

## Qué se protege

| Activo | Dónde vive | Qué pasa si se pierde |
|---|---|---|
| Llave del cliente | archivo con permisos 0600, fuera del repositorio | quien la tenga puede acusar a cualquiera y calcular la huella de todos |
| Tabla de índice a comprador | en el sistema del cliente. Traze nunca la ve | se sabe quién compró |
| Original | en el sistema del cliente | facilita quitar la huella |
| Que un inocente no sea acusado | en el umbral y en el código de Tardos | es peor que no detectar |

## Quién ataca

| Actor | Tiene | Quiere |
|---|---|---|
| Comprador que filtra | su copia y el código fuente | que no lo encuentren |
| Coalición de hasta 3 | sus copias y el código fuente | lo mismo, o que acusen a otro |
| Adversario sin copia marcada | el código fuente | hacer ruido o acusar a alguien |
| Cliente malicioso | su propia llave | acusar a un comprador que no filtró |
| Atacante del servicio | la red | la llave, o usar el detector como oráculo |

Supuesto de Kerckhoffs: el algoritmo, los parámetros y el benchmark son públicos. Solo la llave es secreta.

## Amenazas y controles

| Amenaza | Control hoy | Estado |
|---|---|---|
| Acusar a un inocente desde un archivo limpio | umbral con cota que cuenta todas las geometrías, versiones y palabras (DEC-008) | medido en cada tabla |
| Una coalición fabrica una copia que acusa a un inocente | la palabra de cada comprador es secreta. Ver abajo | acotado y medido. Los formatos 1 y 2, que sí lo permitían, están retirados (DEC-029) |
| Mezclar copias para borrar la huella | código de Tardos para 3 | medido en H3 y H4. Con más de 3 no hay promesa |
| Pasar la huella de un archivo a otro | el contenido entra en la derivación (DEC-011) | fila "contenido equivocado" |
| Robar la copia de otro y filtrarla | ninguno: el archivo lleva la huella de la víctima | aceptado. La acusación dice de quién era la copia, no quién la publicó |
| El cliente acusa en falso | ninguno: tiene la llave y puede marcar en nombre de cualquiera | aceptado. Ver "Qué prueba una acusación" |
| Leer la llave de un registro o de un volcado | `LlaveCliente` no muestra sus bytes, y se borra al soltarla | mejor esfuerzo: puede quedar una copia en la pila |
| Archivo que agota memoria o cuelga el proceso | límites de entrada (DEC-024) y un millón de entradas mutadas en la CI | hecho en Y4M y en el servicio. Falta fuzzing del cuerpo multipart |
| Usar el detector como oráculo | la respuesta HTTP no trae puntaje y hay cupo por cliente (DEC-030) | acotado, no eliminado. Ver "El servicio como oráculo" |
| Un cliente usa la llave de otro | cada petición solo ve las llaves de quien se autenticó, y no arranca si dos clientes comparten llave o acceso | probado con dos clientes a la vez |
| Agotar el servicio | límites antes de leer, lugares, memoria y turnos por cliente, tiempo máximo (DEC-031) | probado con pocas peticiones. Conexiones y cabeceras lentas le tocan al proxy |
| Leer el acceso o los archivos en la red | ninguno: el servicio habla HTTP | exige un proxy con HTTPS |
| Datos en los logs | lista blanca por tipos | probado sobre el binario |
| Quitar la huella sin degradar la imagen | ninguno probado | aceptado y sin receta publicada (DEC-002) |

## ¿Puede una coalición acusar a un inocente? (E11-T002)

Hasta 3 compradores, con sus copias del mismo archivo y el código fuente, sin la llave y sin poder consultar el detector.

### La cota

**5e-4 por detección, igual a ciegas y con el original, con coaliciones de hasta 3.** Es la suma de dos partes:

| Parte | Cota | Depende del tamaño de la coalición |
|---|---|---|
| La primera acusación | 2,5e-4 | no |
| Buscar al segundo y al tercero, solo si ya hubo una acusación | 2,5e-4 | sí, cuenta conjuntos de hasta 3 |

Los dos modos comparten la cifra porque cada uno fija su umbral para ella: el que prueba más hipótesis exige más σ. En
imagen se cuentan todavía las hipótesis de los formatos retirados, así que la probabilidad real es menor.

De dónde sale la primera parte:

Con los formatos 3 y 4, la palabra de cada comprador son 600 valores sorteados con HMAC-SHA256 a partir de la llave, el
contenido y su índice. La palabra del inocente no está en ninguna de las copias de la coalición.

1. Sin la llave, esa palabra no se distingue del azar. Suponer lo contrario es romper HMAC-SHA256.
2. Lo que la coalición entrega depende de sus copias, del código fuente y de su propio azar. Fijadas las
   probabilidades secretas del archivo, es independiente de la palabra del inocente.
3. El puntaje del inocente es entonces una suma de 600 términos independientes, acotados y de media cero, dividida por
   su escala. La desigualdad de Kearns y Saul da `P(puntaje > t) <= exp(-t²/2)`.
4. El umbral suma esa cota sobre los 1.024 compradores y todas las geometrías y versiones, y el total no pasa de 2,5e-4,
   haga lo que haga la coalición.

No supone que la coalición cambie solo lo que ve distinto entre sus copias.

La segunda parte tiene su propio umbral, con ocho veces más hipótesis. Entre 3 culpables hay 6 conjuntos de uno o dos ya
hallados y se cuentan 8. Con 4 serían más de 8 y esa mitad de la cota deja de estar demostrada. La primera sigue valiendo.

### La medición

`cargo run --release -p traze-bench --example incriminacion -- 10000`. Trabaja sobre las correlaciones que ve el detector
y le regala a la coalición lo que tendría que estimar. No produce ningún archivo.

10.000 coaliciones por fila, de 1 a 3 compradores, y 10.210.000 puntajes de inocentes. Umbral ciego de 6,78 σ.

| Estrategia | Peor inocente, σ | Sobre 3 σ (cota 1,1e-2) | Sobre 4 σ (cota 3,4e-4) | Sobre 5 σ (cota 3,7e-6) | Inocentes acusados | Acusado el elegido |
|---|---|---|---|---|---|---|
| Promedio | 4,99 | 1,0e-3 | 1,8e-5 | 0 | 0 | 0 |
| El valor menos común en cada posición | 4,99 | 1,1e-3 | 1,9e-5 | 0 | 0 | 0 |
| Solo la diferencia entre copias, amplificada | 5,49 | 1,1e-3 | 1,8e-5 | 4,4e-7 | 0 | 0 |
| Signo al azar donde difieren | 5,37 | 1,1e-3 | 2,0e-5 | 9,8e-8 | 0 | 0 |
| Todo a uno donde difieren | 4,99 | 1,1e-3 | 2,1e-5 | 0 | 0 | 0 |
| Toda la energía en 30 posiciones | 4,65 | 9,3e-4 | 1,2e-5 | 0 | 0 | 0 |
| Conoce las probabilidades y escribe siempre el valor raro | 5,59 | 1,1e-3 | 2,3e-5 | 2,0e-7 | 0 | 0 |
| Inventa una palabra para el inocente | 5,13 | 1,1e-3 | 2,3e-5 | 2,9e-7 | 0 | 0 |
| Control: tiene la copia del inocente | 24,24 | 2,0e-3 | 1,0e-3 | 9,8e-4 | 10000 | 10000 |

El control comprueba que la medición puede fallar: con la palabra del inocente en la mano, lo acusa siempre. Las filas de
mezcla del [benchmark](../BENCHMARK.md) miden lo mismo sobre imágenes y clips.

### Los formatos 1 y 2 no resistían, y se retiraron

Usaban un código público. Quien conoce su índice conoce su palabra, y con dos copias sabe qué signo corresponde a cada
valor donde las copias difieren. En la medición
acusó al inocente elegido en 9.973 de 10.000.

- Los formatos 3 y 4 no tienen ese problema porque la palabra es secreta.
- Una copia con formato 4 no sirve para fabricar una con formato 1 o 2: cada versión deriva su propio patrón.
- Nunca hubo una versión pública que escribiera esos formatos.
- Desde el 2026-12-25 el detector no los lee (DEC-029). Una prueba escribe la palabra fabricada en una imagen, comprueba
  que está ahí y que con el código viejo pasaba el umbral, y exige 0 acusados en imagen y en video.

### Lo que la cota no cubre

- **Muchos intentos.** Vale por detección. Revisar 1.000 archivos preparados por la coalición multiplica por 1.000.
- **Un oráculo.** Si la coalición puede subir archivos y ver el puntaje, puede ajustar la copia paso a paso y la
  independencia se pierde. Ver "El servicio como oráculo".
- **La copia robada.** Con el archivo de la víctima no hace falta fabricar nada.
- **La llave filtrada.** Hay que rotarla y desconfiar de toda detección posterior con ella (DEC-018).

## El servicio como oráculo

**Qué se ve.** A quién se acusa, o a nadie. No sale el puntaje, ni lo cerca que quedó.

**Acusar a un inocente.** Sin puntaje, repetir consultas ayuda poco. Mientras el inocente no ha sido acusado, su palabra
no cambió ninguna respuesta: si hubiera sido la de mayor puntaje sobre el umbral, estaría acusado, y si no llegó al umbral
el resultado es el mismo que sin él. Lo que el atacante aprendió hasta ahí es independiente de esa palabra, y la cota
vuelve a valer en la consulta siguiente. Con N consultas la probabilidad no pasa de N × 5e-4, aunque cada una se elija
según las anteriores. Con el cupo de 100 son 5e-2 por cliente y día en el peor caso. Es un argumento y una cota, no una
medición. Lo medido por detección está muy por debajo.

**Con el puntaje a la vista** cada respuesta depende de la palabra del inocente y ese argumento se cae. Por eso
`TRAZE_MOSTRAR_PUNTAJE` pide aceptar el riesgo.

**Borrar la huella propia.** Aquí el oráculo sí sirve: quien tiene una copia prueba cambios hasta que deja de acusar. El
cupo solo lo hace lento. La defensa es que la plataforma no ofrezca la detección a sus compradores, y la
[guía de integración](../guias/INTEGRACION.md) lo exige.

**Lo que queda:**

- El cupo vive en memoria. Reiniciar lo pone en cero y cada réplica tiene el suyo.
- Quien consigue el acceso de un cliente tiene su cupo y puede marcar en su nombre.
- El tiempo de respuesta cambia con la imagen y con si hubo marca. No se midió cuánto dice sobre el puntaje.
- Un 503 en una detección también gasta cupo.

## Qué prueba una acusación

Que el archivo contiene la huella que el cliente asignó a ese índice, con una probabilidad de error acotada. No prueba
quién lo publicó. Tampoco protege al comprador de un cliente deshonesto, que tiene la llave y podría fabricar la
prueba. Para eso haría falta un protocolo en el que el cliente no conozca la copia final, y está fuera del alcance.
