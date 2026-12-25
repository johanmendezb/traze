# Guía de integración

Para una plataforma que entrega imágenes a compradores y quiere saber de quién era una copia filtrada. Usa el servicio
HTTP desde tu servidor. Para instalarlo y vigilarlo, ver [OPERACION.md](OPERACION.md).

## Qué guardas tú

Traze no guarda nada. De tu lado quedan:

| Dato | Para qué |
|---|---|
| El original, byte a byte | detectar con más margen. Si lo vuelves a guardar o comprimir ya no sirve |
| El contenido (`x-traze-contenido`) | detectar sin el original. Es el SHA-256 del archivo que enviaste |
| La tabla de token a comprador, por archivo | saber a quién corresponde el resultado |

El token es un índice de 0 a 1023. Asigna uno distinto a cada comprador de un mismo archivo. El mismo índice puede ser de
otra persona en otro archivo. Con más de 1.024 compradores, usa otra versión del original (basta con un byte distinto en
los metadatos) y guarda sus contenidos por separado. No se ha medido qué pasa si se mezclan copias de dos versiones.

## Acceso

Cada petición a `/v1` lleva `Authorization: Bearer ACCESO`. Quien opera el servicio te lo entrega. Guárdalo como una
contraseña y no lo pongas en una página ni en una aplicación. Usa siempre HTTPS.

## Marcar: `POST /v1/embed`

Cuerpo `multipart/form-data`:

| Campo | Obligatorio | Valor |
|---|---|---|
| `archivo` | sí | imagen PNG, JPEG o WebP |
| `token` | sí | índice de 0 a 1023 |
| `formato` | no | `png`, `jpeg` o `webp`. Si falta, el de la entrada |
| `visible` | no | texto que se ve en la copia, hasta 64 letras latinas, números y signos comunes |
| `posicion` | no | `abajo` (por defecto), `centro` o `arriba` |
| `metadatos` | no | `true` escribe una referencia opaca. Solo PNG y JPEG |
| `invisible` | no | `false` quita la huella, y esa copia no se podrá rastrear |

Responde 200 con la imagen marcada en el cuerpo y su contenido en `x-traze-contenido`.

```
curl -H "Authorization: Bearer $ACCESO" -F archivo=@original.jpg -F token=37 -o copia.jpg -D - \
  https://traze.ejemplo/v1/embed
```

La salida solo conserva los píxeles. Los metadatos del original no pasan, tampoco la orientación de la cámara ni el perfil
de color. Gira la imagen y pásala a sRGB antes de marcarla.

## Detectar: `POST /v1/detect`

| Campo | Obligatorio | Valor |
|---|---|---|
| `sospechosa` | sí | la copia filtrada |
| `original` | uno de los dos | el mismo archivo que marcaste |
| `contenido` | uno de los dos | identificador de un original posible. Se repite, hasta 100 por defecto |

Responde 200, haya marca o no:

```json
{"esquema":1,"marca":true,"compradores":["37"],"contenido":"64 caracteres hexadecimales"}
{"esquema":1,"marca":false,"compradores":[],"contenido":null}
```

Si alguien mezcló dos o tres copias, `compradores` puede traer varios. El
[esquema](../tecnico/esquema-deteccion.json) es estable y también lo cumple `traze detect --formato json`.

### Reglas para no regalar un oráculo

- **No conectes la detección a nada que use un comprador.** Quien puede subir archivos y ver si acusan puede probar
  cambios hasta que su copia deje de acusar.
- Las detecciones tienen un cupo por cliente. Úsalas solo con archivos que ya se filtraron.
- La respuesta no trae puntaje a propósito. Si necesitas un informe con puntajes, córrelo con la CLI y la llave en una
  máquina tuya.
- La referencia de los metadatos es una pista. Cualquiera puede copiarla de un archivo a otro. Solo la huella acusa.

El resultado dice de quién era la copia y no quién la publicó. Ver el
[modelo de amenazas](../seguridad/MODELO-DE-AMENAZAS.md).

## Errores

Cuerpo `{"error":{"codigo":"...","mensaje":"..."}}`. Decide con `codigo`; el mensaje puede cambiar.

| HTTP | `codigo` | Qué hacer |
|---|---|---|
| 400 | `pedido_invalido`, `imagen_invalida` | corregir la petición |
| 401 | `sin_acceso` | revisar el acceso |
| 404, 405 | `ruta_desconocida`, `metodo_no_admitido` | revisar la dirección |
| 408 | `subida_lenta` | reintentar con mejor conexión |
| 413 | `cuerpo_grande`, `fuera_de_limites` | reducir la imagen |
| 415 | `tipo_no_admitido`, `formato_no_admitido`, `video_no_admitido` | enviar PNG, JPEG o WebP |
| 429 | `demasiadas_peticiones`, `servicio_lleno`, `sin_cupo` | esperar lo que dice `retry-after` |
| 500 | `error_interno` | avisar con el `x-peticion-id` |
| 503 | `tiempo_agotado` | esperar lo que dice `retry-after` y reintentar pocas veces |

Una detección cortada con 503 gasta cupo si ya había empezado a calcular. Toda respuesta trae `x-peticion-id`.

Si el cuerpo pasa del máximo, el servicio responde sin leerlo y cierra. Algunos clientes muestran eso como conexión
cortada. Enviar `Expect: 100-continue` lo evita.

## Límites por defecto

256 MB por petición, 20.000 píxeles por lado, 100 millones de píxeles, 10 peticiones a la vez por cliente, 60 segundos y
100 detecciones cada 24 horas. Quien opera el servicio los puede cambiar.

El servicio no recibe video. Un clip Y4M de 1080p pasa de 256 MB en menos de 90 cuadros. Para video, usa la CLI.

## Versiones de la API

La dirección lleva la versión (`/v1/`). Dentro de ella solo se agregan campos opcionales, códigos de error y cabeceras.
Quitar o cambiar algo pide `/v2/`, y `/v1/` sigue funcionando hasta una fecha que se anuncia en el CHANGELOG. La detección no se versiona con la API: una
copia marcada se sigue leyendo según [FORMATO-DE-CARGA.md](../tecnico/FORMATO-DE-CARGA.md).
