# Cambios

## H2 (2026-12-23), sin publicar

### Agregado
- Detección sin el original, con uno o varios contenidos candidatos (`traze detect --contenido`).
- Resistencia a rotación, volteo, escala anisótropa y recortes de hasta 75 %, con y sin el original.
- Formato de carga v2 con plantilla de sincronización. `traze embed` imprime el identificador de contenido.
- Benchmark en los dos modos, con error de geometría y filas de geometría continua, contenido equivocado,
  plantilla ajena y registro forzado a fallar.

### Cambiado
- Se marca con la versión 2. Las copias de la versión 1 se siguen detectando, solo con el original.
- El umbral informado pasa de 6,86 a 6,97 σ.
- La corrida rápida del benchmark usa 200 pruebas por fila y 1.000 en las que 200 no deciden.

### Corregido
- Recorte con escala en degradados fallaba con el original. La fila pasa de 98,34 % a 100,00 %.

## H1 (2026-12-23), sin publicar

### Agregado
- Marca invisible por comprador en imágenes y detección con el original tras recorte, escala, JPEG y sus
  combinaciones.
- Formato de carga v1 con versión del algoritmo, identificador de llave y contenido.
- CLI `traze embed` y `traze detect`, con llaves anteriores y límites de entrada.
- Benchmark con metas exigidas en la CI, tabla de tamaños reales y puntaje de inocentes.
- Arnés de propiedades y pruebas doradas.

### Cambiado
- La derivación de semillas usa HMAC-SHA256.
- El código corrector pasa de RM(1,9) a [512, 10, 240], sin palabras complementarias.
- El puntaje tiene un máximo de 22,6 σ y una cota demostrable de acusación falsa.

### Corregido
- Un registro corrido 4 píxeles acusaba a otro comprador.
- Una copia comparada con otro original del mismo cliente acusaba.
- El puntaje se inflaba con pocas posiciones observadas.

### Seguridad
- La CLI rechaza llaves que otros usuarios puedan leer.
- Los límites de tamaño se comprueban antes de decodificar.
