# syntax=docker/dockerfile:1
# Servicio HTTP de Traze: un binario estático sobre una imagen vacía. Sin llaves dentro.
# Construir y comprobar que es reproducible: docs/guias/OPERACION.md.

# Fijada por resumen: la misma entrada da el mismo binario. rust 1.100.1 sobre Alpine 3.25.
FROM rust:1.100.1-alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS construir
ARG TRABAJOS=4
# Fecha fija para todo lo que la use.
ARG SOURCE_DATE_EPOCH=0
ENV SOURCE_DATE_EPOCH=$SOURCE_DATE_EPOCH \
    CARGO_INCREMENTAL=0 \
    RUSTFLAGS="-C target-feature=+crt-static -C strip=symbols --remap-path-prefix=/codigo=/traze --remap-path-prefix=/usr/local/cargo/registry/src=/crates"
WORKDIR /codigo
COPY Cargo.toml Cargo.lock ./
COPY crates crates
# Con --target, las opciones de arriba no llegan a los macros, que en musl no pueden ser estáticos.
RUN destino="$(rustc -vV | sed -n 's/^host: //p')" \
    && nice -n 18 cargo build --locked --release -j "$TRABAJOS" --target "$destino" -p traze-service \
    && install -D -m 0555 "target/$destino/release/traze-service" /salida/traze-service \
    && find /salida -exec touch -d "@$SOURCE_DATE_EPOCH" {} +

FROM scratch
COPY --from=construir /salida/ /
# Usuario sin nombre ni privilegios.
USER 65532:65532
# Dentro del contenedor hay que escuchar en todas las interfaces. Publica el puerto solo donde haga falta.
ENV TRAZE_DIRECCION=0.0.0.0:8080 TRAZE_CLIENTES=/llaves/clientes
EXPOSE 8080
# El proceso 1 ignora SIGTERM si no lo maneja. No hay estado que guardar.
STOPSIGNAL SIGKILL
ENTRYPOINT ["/traze-service"]
