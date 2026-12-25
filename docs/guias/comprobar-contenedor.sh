#!/bin/sh
# Construye la imagen dos veces sin caché y comprueba que el binario es el mismo, que pesa menos de 50 MB y
# que arranca sin llaves, sin privilegios y con el disco de solo lectura. No publica nada.
set -eu
cd "$(dirname "$0")/../.."
imagen=traze-service:comprobar
carpeta=$(mktemp -d)
contenedor=
limpiar() {
    [ -z "$contenedor" ] || docker rm -f "$contenedor" >/dev/null
    rm -rf "$carpeta"
}
trap limpiar EXIT

for i in 1 2; do
    docker build --no-cache -q --build-arg TRABAJOS="${TRABAJOS:-4}" -t "$imagen" . >/dev/null
    contenedor=$(docker create "$imagen")
    docker cp "$contenedor:/traze-service" "$carpeta/$i" >/dev/null
    docker rm "$contenedor" >/dev/null
    contenedor=
done
cmp "$carpeta/1" "$carpeta/2"
echo "binario igual en las dos construcciones, $(wc -c <"$carpeta/1") bytes"

tamano=$(docker image inspect "$imagen" --format '{{.Size}}')
echo "imagen de $tamano bytes"
[ "$tamano" -lt 50000000 ]

contenedor=$(docker run -d --read-only --cap-drop ALL --security-opt no-new-privileges \
    -p 127.0.0.1::8080 "$imagen")
puerto=$(docker port "$contenedor" 8080/tcp | sed 's/.*://')
i=0
until curl -fsS "http://127.0.0.1:$puerto/salud"; do
    i=$((i + 1))
    [ "$i" -lt 30 ]
    sleep 1
done
codigo=$(curl -s -o /dev/null -w '%{http_code}' -X POST "http://127.0.0.1:$puerto/v1/embed")
echo "sin llaves, embed responde $codigo"
[ "$codigo" = 401 ]
