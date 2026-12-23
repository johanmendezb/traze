# Revisión adversa del benchmark de H1

Pregunta: ¿son creíbles los aciertos de 100 % y los márgenes de 50 a 137 σ de la primera tabla?

Hipótesis: el detector acusa por azar o por construcción en casos que el benchmark no medía.

Método: sondas sobre el detector de la primera parte de H1 (commit `af107a8`), con el registro forzado
a fallar, imágenes pequeñas y originales cambiados.

Semilla: 0xCA11 y 0xCA22 más el índice de la prueba, fuera del rango de medición.

## Resultado

| Sonda | Acusaciones falsas |
|---|---|
| Copia plana marcada, registro corrido 4 px en horizontal | 300 de 300 |
| Lo mismo, 4 px en vertical | 300 de 300 |
| Lo mismo, 2 px en los dos ejes | 26 de 300 |
| Copia plana marcada, comparada con otro original | 300 de 300 |
| Archivo limpio de 48x48 con JPEG 75 | 5 de 3.000 |
| Archivo limpio de 64x64 a 256x256 con JPEG 75 | 0 de 12.000 |

1. **Comprador complementario.** RM(1,9) contiene el complemento de cada palabra. Correr 4 px invierte
   los coeficientes de período 8 y convierte la palabra de un comprador en la de otro. Todas las falsas
   por registro corrido eran el complemento exacto. Es la causa de las falsas de JPEG 50 que la nota de
   H1 atribuía a "la huella desplazada".
2. **Original equivocado.** La derivación usaba un contenido fijo: todos los archivos de un cliente
   llevaban la misma huella y la acusación pasaba de un archivo a otro.
3. **Puntaje inflado.** El sigma se estimaba con la energía que quedaba tras quitar la palabra elegida.
   Con pocas posiciones observadas esa energía tiende a cero y el puntaje crece sin límite. Con la
   marca presente, lo que crecía era la relación señal a ruido, no la evidencia contra el azar. De ahí
   los 137 σ.

## Decisión

- Código [512, 10, 240] sin complementos: una correlación negativa no acusa a nadie.
- El contenido entra en la derivación.
- Puntaje `<r, palabra> / |r|`, con cota de Hoeffding y máximo posible de 22,6 σ.
- Filas nuevas de llave equivocada y original equivocado, y tabla de puntaje de inocentes.
- Las tres sondas quedan como pruebas del núcleo.
