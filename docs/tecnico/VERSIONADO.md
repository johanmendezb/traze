# Qué cuenta como cambio mayor

El proyecto sigue semver (DEC-022). Hasta la 1.0.0, un cambio mayor sube el segundo número.

| Pieza | Cambio mayor | Cambio menor |
|---|---|---|
| Formato de carga | dejar de detectar copias ya entregadas | marcar con una versión nueva y leer las anteriores |
| `traze-core` | quitar o cambiar algo público | agregar |
| CLI | cambiar un argumento, un código de salida o un campo del JSON | agregar opciones o campos opcionales |
| API HTTP | pide otro prefijo, `/v2/` | agregar campos opcionales, cabeceras o códigos de error |
| Respuesta de detección | sube `esquema` | agregar un campo que hay que pedir |
| Archivo de llave | dejar de leer uno anterior | una cabecera nueva que convive con la de antes |

Retirar una versión del formato que permite acusar a un inocente es cambio mayor y se hace igual (DEC-029).
