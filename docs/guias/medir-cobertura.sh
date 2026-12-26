#!/bin/sh
# Cobertura de líneas de traze-core con las pruebas de core, la CLI y el servicio (E9-T020). Falla si queda bajo la
# meta. Solo usa la instrumentación de rustc y las herramientas LLVM del propio toolchain:
#   rustup component add llvm-tools
# Uso, desde cualquier carpeta del repositorio:
#   docs/guias/medir-cobertura.sh
# Variables: META (85), TRABAJOS (4).
set -eu

META="${META:-85}"
TRABAJOS="${TRABAJOS:-4}"
cd "$(dirname "$0")/../.."
raiz="$(pwd)"
salida="$raiz/target/cobertura"
herramientas="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin"
if [ ! -x "$herramientas/llvm-cov" ] || [ ! -x "$herramientas/llvm-profdata" ]; then
    echo "faltan las herramientas LLVM: rustup component add llvm-tools" >&2
    exit 2
fi

export CARGO_TARGET_DIR="$salida/target"
export RUSTFLAGS="-C instrument-coverage"
export LLVM_PROFILE_FILE="$salida/perfiles/%p-%m.profraw"
# Los perfiles de una corrida anterior falsearían la cifra.
mkdir -p "$salida/perfiles"
find "$salida/perfiles" -name '*.profraw' -exec rm -f {} +

# Las pruebas de attacks y bench tardan mucho instrumentadas y no son las que cubren core.
paquetes="-p traze-core -p traze-cli -p traze-service"
# La prueba que se salta espera a que termine un cálculo largo e instrumentado no acaba en su plazo. Mide el
# servicio, no core, y corre en la CI de cada cambio.
# shellcheck disable=SC2086
cargo test $paquetes --release --locked -j "$TRABAJOS" -- --test-threads="$TRABAJOS" \
    --skip calculo_que_sigue_tras_el_corte

"$herramientas/llvm-profdata" merge -sparse "$salida"/perfiles/*.profraw -o "$salida/total.profdata"

# Los ejecutables de prueba y los dos binarios que las pruebas arrancan.
objetos="$(cargo test $paquetes --release --locked -j "$TRABAJOS" --no-run --message-format=json 2>/dev/null |
    sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' | sort -u)"
set --
for o in $objetos; do
    set -- "$@" -object "$o"
done
[ "$#" -gt 0 ] || { echo "no se encontraron ejecutables" >&2; exit 2; }

"$herramientas/llvm-cov" export -format=lcov -instr-profile="$salida/total.profdata" "$@" >"$salida/total.lcov"

# Cuentan las líneas de crates/core/src sin los módulos de pruebas (van al final de cada archivo) ni el
# arnés de propiedades. Con ellos la cifra saldría inflada.
awk -v raiz="$raiz/" -v meta="$META" '
    /^SF:/ {
        archivo = substr($0, 4)
        cuenta = index(archivo, "/crates/core/src/") > 0 && archivo !~ /\/prueba\.rs$/
        corte = 0
        if (cuenta) {
            n = 0; previa = ""
            while ((getline linea < archivo) > 0) {
                n++
                if (previa == "#[cfg(test)]" && linea ~ /^mod /) { corte = n - 1; break }
                previa = linea
            }
            close(archivo)
            sub(raiz, "", archivo)
        }
        next
    }
    cuenta && /^DA:/ {
        split(substr($0, 4), d, ",")
        if (corte && d[1] + 0 >= corte) next
        lineas[archivo]++; total++
        if (d[2] + 0 > 0) { cubiertas[archivo]++; bien++ }
    }
    END {
        if (total == 0) { print "sin datos de traze-core" > "/dev/stderr"; exit 2 }
        for (a in lineas)
            printf "%6.2f %%  %5d de %5d  %s\n", 100 * cubiertas[a] / lineas[a], cubiertas[a], lineas[a], a | "sort -n"
        close("sort -n")
        p = 100 * bien / total
        printf "traze-core: %.2f %% de líneas (%d de %d). Meta: %s %%.\n", p, bien, total, meta
        exit (p < meta)
    }
' "$salida/total.lcov"
