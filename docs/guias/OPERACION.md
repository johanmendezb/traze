# Guía de operación del servicio

## Llaves y accesos

El archivo de clientes vive fuera de la imagen y del repositorio. Se crea con la CLI:

```
traze keygen tienda-2.key --id 2
traze keygen --acceso tienda.acceso     # imprime la línea "acceso ..." para el archivo de clientes
```

```
# clientes
operador HUELLA_DE_UN_ACCESO
cliente tienda
acceso HUELLA_DE_UN_ACCESO
llave activa traze1:2:HEX
llave anterior traze1:1:HEX
```

- Del acceso solo se guarda su huella SHA-256. El acceso en claro se le entrega al cliente.
- `operador` es opcional y abre `/metricas`.
- Permisos 0600. Se admite lectura del grupo, que es como montan los secretos algunos orquestadores.
- Sin archivo, el servicio arranca y responde 401 a todo. Con un archivo mal escrito no arranca.
- Los cambios se leen al reiniciar.

**Rotar una llave:** crea una con un identificador nuevo, ponla como `activa`, pasa la de antes a `anterior` y reinicia.
Lo ya marcado se sigue detectando. **Si una llave se filtró**, rota y desconfía de toda detección posterior con ella:
quien la tenga puede fabricar copias de cualquier comprador. **Rotar un acceso:** agrega otra línea `acceso`, cambia el
cliente y borra la vieja.

## Contenedor

```
docker build -t traze-service .
docker run --read-only --cap-drop ALL --security-opt no-new-privileges --memory 4g \
  --user "$(id -u)" -v /ruta/privada/clientes:/llaves/clientes:ro -p 127.0.0.1:8080:8080 traze-service
```

El usuario por defecto es 65532. En Linux tiene que poder leer el archivo, por eso el ejemplo usa `--user`.
`docs/guias/comprobar-contenedor.sh` construye dos veces, compara los binarios, mide el tamaño y arranca sin llaves.
La igualdad vale para una misma arquitectura.

Pon delante un proxy con HTTPS. El servicio habla HTTP sin cifrar y no limita conexiones abiertas ni cabeceras lentas:
eso le toca al proxy, igual que frenar intentos de acceso.

## Variables

| Variable | Por defecto | Qué hace |
|---|---|---|
| `TRAZE_DIRECCION` | `127.0.0.1:8080` | dónde escucha. En el contenedor, `0.0.0.0:8080` |
| `TRAZE_CLIENTES` | ninguno | ruta del archivo de clientes. En el contenedor, `/llaves/clientes` |
| `TRAZE_MAX_CUERPO_MB` | 256 | tamaño de una petición |
| `TRAZE_MAX_PIXELES`, `TRAZE_MAX_LADO` | 100000000, 20000 | tamaño de una imagen |
| `TRAZE_CONCURRENCIA` | núcleos | cálculos a la vez. Un cliente usa como mucho la mitad |
| `TRAZE_ADMITIDAS` | 50 | peticiones dentro, contando las que suben o esperan |
| `TRAZE_POR_CLIENTE` | 10 | lo mismo, por cliente |
| `TRAZE_MEMORIA_ENTRADA_MB` | 1024 | cuerpos en memoria. Un cliente usa como mucho la mitad |
| `TRAZE_TIEMPO_S` | 60 | tiempo total de una petición |
| `TRAZE_CUPO_DETECCIONES`, `TRAZE_CUPO_VENTANA_S` | 100, 86400 | detecciones por cliente y periodo |
| `TRAZE_MAX_CONTENIDOS` | 100 | originales candidatos en una detección |
| `TRAZE_MOSTRAR_PUNTAJE` | `no` | ver abajo |
| `TRAZE_NIVEL` | `info` | con `depuracion` se anotan los tiempos por etapa de cada detección |

Un valor fuera de rango no deja arrancar. Ningún límite se puede quitar.

`TRAZE_MEMORIA_ENTRADA_MB` cuenta los archivos como llegan. Una imagen decodificada ocupa mucho más, así que fija también
la memoria del contenedor. Si la tuya es poca, baja `TRAZE_MAX_PIXELES` y `TRAZE_CONCURRENCIA`.

### El riesgo de mostrar el puntaje

`TRAZE_MOSTRAR_PUNTAJE=acepto-el-riesgo` agrega puntajes y umbral a cada detección, para todos los clientes. Con el
puntaje a la vista, un atacante que consulte sabe si cada cambio lo acerca a borrar su huella o a parecerse a otra. La
cota de acusar a un inocente deja de valer. Úsalo solo si nadie fuera de tu equipo puede provocar una detección ni ver su
respuesta. El arranque lo anota con nivel `aviso`.

## Cálculos que siguen tras un corte

Un cálculo no se puede interrumpir. Si pasa del tiempo máximo, el cliente recibe 503 y el cálculo termina por su cuenta.
Mientras tanto conserva su turno y su memoria, así que repetir peticiones lentas no acumula trabajo. `/salud` sigue
respondiendo. Si `traze_calculos_abandonados_total` crece, baja el tamaño de imagen o los contenidos, o sube el tiempo.

El cupo vive en memoria. Un reinicio lo pone en cero, y dos réplicas dan el doble. Divídelo entre las réplicas.

## Logs y métricas

Una línea JSON por petición en stderr: `ts_ms`, `nivel`, `evento`, `peticion_id`, `ruta`, `codigo`, `duracion_ms`,
`cliente`, `error`, `bytes`, `espera_ms` y `calculo_ms`. El código 499 es un cliente que se fue antes de la respuesta.
`/salud` no se anota. Nunca salen llaves, accesos, tokens, contenidos ni nombres de archivo.

Con `TRAZE_NIVEL=depuracion` cada detección agrega una línea `etapas` con `peticion_id`, `decodificar_ms`, `alinear_ms`
y `detectar_ms`. No lleva puntajes ni quién salió acusado.

`GET /metricas` pide el acceso del operador, porque sus contadores dicen si una detección acertó.

| Alerta sugerida | Señal |
|---|---|
| Errores del servicio | más de 1 % de códigos 5xx en 5 minutos |
| Lentitud | percentil 99 de `traze_duracion_segundos` cerca de `TRAZE_TIEMPO_S` |
| Falta capacidad | `traze_calculos_activos` igual a `TRAZE_CONCURRENCIA` durante minutos |
| Alguien prueba accesos | subida de códigos 401 |
| Alguien usa el detector como oráculo | código 429 en `detect`, o un cliente que gasta su cupo todos los días |
| Memoria | la del proceso cerca del límite del contenedor |

Son puntos de partida y no se han ajustado con carga real.
