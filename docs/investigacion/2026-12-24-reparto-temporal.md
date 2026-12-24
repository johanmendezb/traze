# Reparto de la palabra en el tiempo (E8-T012)

Pregunta: ¿conviene repartir la palabra en segmentos de cuadros o repetirla completa en cada cuadro?

Hipótesis: el plan suponía segmentos. Con ellos cada cuadro lleva menos posiciones y más evidencia de cada una.

Método: `cargo run --release -p traze-bench --example prototipo_video -- 24`. 24 clips sintéticos de 320x192 y
300 cuadros. Detección ciega con la geometría conocida. A los repartos por segmentos se les regala la sincronía:
el detector sabe qué segmento lleva cada cuadro. En la práctica habría que buscarla y contar esas pruebas en el
umbral.

Semilla: solo la de calibración.

## Resultado

Puntaje del comprador en σ, mediana y peor clip entre paréntesis.

| Reparto | 1 cuadro | 3 s, 16 cuadros | 3 s sin 30 %, JPEG 50, 4 cuadros | Lo mismo, 16 cuadros | Promedio de 5 cuadros, 16 cuadros |
|---|---|---|---|---|---|
| **Entera en cada cuadro** | 18,67 (17,59) | 19,60 (18,76) | 18,92 (18,18) | 19,23 (18,38) | 19,33 (18,57) |
| 2 partes de 15 cuadros | 14,84 (14,15) | 21,39 (20,71) | 20,38 (18,05) | 20,87 (20,08) | 21,15 (20,57) |
| 4 partes de 15 cuadros | 11,12 (10,53) | 21,70 (20,45) | 17,97 (17,52) | 21,14 (20,08) | 21,50 (20,30) |
| 4 partes de 30 cuadros | 10,99 (10,45) | 20,69 (18,86) | 18,04 (16,64) | 19,91 (18,42) | 20,60 (18,76) |
| 6 partes de 30 cuadros | 9,16 (8,68) | 16,78 (15,68) | 14,76 (13,86) | 16,44 (15,33) | 16,73 (15,62) |
| Entera, 4 tablas que se turnan cada 15 cuadros | 18,55 (17,53) | 22,05 (21,48) | 21,17 (20,45) | 21,94 (21,14) | 21,96 (21,30) |

- Todos pasan el umbral de 6,64 σ con 3 s de clip. Repartir gana hasta 2 σ donde ya sobran 12.
- Con un solo cuadro repartir pierde entre 4 y 10 σ.
- Con 6 partes de 30 cuadros la palabra tarda 6 s en pasar completa. Un recorte de 3 s pierde la mitad.

## El atacante que promedia cuadros

- **Promediar cuadros vecinos** no borra la marca: 19,33 σ con ventanas de 5 cuadros. Está quieta y la escena no.
- **Promediar muchos cuadros para ver el patrón** sí funciona. La correlación entre ese promedio y la huella
  verdadera es 0,78 de mediana con la palabra entera y 100 cuadros. No se probó restarla.
- Repartir no lo evita. Con 4 partes, o con 4 tablas que se turnan, quedan 25 cuadros por patrón y la correlación
  solo baja a 0,74.

## Parpadeo

La huella no cambia de lugar entre cuadros. Solo cambia su fuerza cuando cambia el bloque: 1,73 % de media entre
cuadros vecinos en este prototipo. Un reparto por segmentos agrega un cambio de patrón completo en cada frontera.

## Decisión

La palabra va completa en todos los cuadros, con el formato v3 de imagen y el clip como contenido.

- Un cuadro suelto basta, y el detector de imágenes lo reconoce.
- Quitar, repetir o reordenar cuadros no rompe nada en el modo ciego. No hay segmentos que buscar ni que contar.
- Se renuncia a 1 o 2 σ de margen y a una defensa pequeña contra quien estima la huella. Ese riesgo sigue abierto
  (R-23) y es mayor en video que en imagen, porque un solo clip ya trae cientos de cuadros.

La hipótesis era falsa: con 600 posiciones por cuadro no hacía falta repartir.

## Cuadros parecidos y falsas acusaciones

Sumar un puntaje por cuadro y dividir por la raíz del número de cuadros supone que son independientes. En clips
marcados con otra llave esa cuenta tiene una varianza de unas 15 veces la debida y llega a 19 σ en un inocente. El
detector suma las correlaciones por posición y normaliza una sola vez, por la energía de la suma. Así la varianza
queda en 1. La tabla completa está en la [nota de H4](../notas/H4.md).
