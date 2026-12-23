# Cambios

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
