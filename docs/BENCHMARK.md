# Formato del benchmark

Fijado antes del primer embebedor (pendiente de PLAN.md).

## Qué cuenta y qué no

- El detector recibe la copia, el original, el identificador de contenido y la llave. No recibe el
  comprador, el ataque, sus parámetros ni la semilla.
- **Margen**: mediana de puntaje menos umbral. El puntaje no puede pasar de 22,6 σ.
- El ataque de escala usa el remuestreo del crate `image` con filtro al azar (bilineal, bicúbico o
  Lanczos-3), no el del detector.
- Filas sin culpable: archivo limpio, llave de otro cliente y original equivocado. Toda acusación en
  ellas es falsa.
- La fila "Archivo limpio, sin marca" sortea un ataque que cambie los píxeles. Sin ataque o con solo
  recorte, un archivo limpio es idéntico al original y no acusar es trivial.

## Semillas

- `SEMILLA_BASE = 20261213`: de ella se derivan escenas, compradores, ataques y llaves de prueba de
  la medición. Publicada; cualquiera reproduce la tabla.
- `SEMILLA_CALIBRACION = 0xCA11B00000000000`: rango propio para calibrar umbrales. Nunca se mide con
  ella (DEC-009).
- La semilla de cada prueba es una derivación de (semilla base, ataque, parámetro, índice de prueba),
  de modo que agregar un ataque no cambia los resultados de los demás.

## Tamaño

- Corrida completa: 10.000 pruebas por fila, 1.000 compradores por archivo.
- Corrida rápida (`--rapido`, para la CI de cada commit): 1.000 pruebas por fila con las mismas
  semillas; la completa corre al cerrar cada hito.

- Tamaños reales (`--tamanos`): 1080x1350 con 2.000 pruebas por fila y 4000x3000 con 120. Va aparte
  porque no alcanza para afirmar 0,1 % de falsas por fila.
- `--calibracion` usa la semilla de calibración, para ajustar parámetros sin mirar la medición.

## Columnas por fila

`ataque, parametro, modo, pruebas, aciertos_pct, falsas_pct, margen_sigma_mediana,
intervalo_95_aciertos, meta_aciertos, meta_falsas, cumple`

El intervalo del 95 % es el de Wilson. Una fila cumple si el límite inferior del intervalo de
aciertos llega a la meta y la tasa de falsas está en o bajo la meta (con 10.000 pruebas, ≤10 casos).

## Salidas

- `salidas/bench-<version>.csv` con todas las filas.
- `salidas/bench-<version>.md` con la tabla legible, invisibilidad, puntaje de inocentes y tiempos.
- `salidas/bench-<version>-tamanos.md` y un CSV por tamaño.
- `salidas/` está fuera del repositorio; la tabla de cada hito se copia a `docs/ROADMAP.md`.

## Comando

```
cargo run --release -p traze-bench -- --semilla 20261213 [--rapido] [--exigir-metas] [--solo <ataque>] [--detalle]
cargo run --release -p traze-bench -- --tamanos
cargo run --release -p traze-bench -- --velocidad
```
