# Dependencias

Directas, las de DEC-001. Revisadas el 2026-12-25 con `cargo tree` y `cargo deny check`: sin avisos de seguridad, y todas
con licencia permisiva. Las reglas están en `deny.toml` y corren en cada push y cada semana.

| Crate | Dónde | Para qué | Trae consigo |
|---|---|---|---|
| `image` | núcleo | leer y escribir PNG, JPEG y WebP | `png`, `zune-jpeg`, `image-webp`, compresión (`flate2`, `miniz_oxide`, `fdeflate`), perfiles de color (`moxcms`, `pxfm`) |
| `clap` | CLI, benchmark, fuzzing | argumentos | sus macros y el color de la terminal (`anstream`, `anstyle`) |
| `axum` | servicio | rutas y multipart | `hyper`, `http`, `tower`, `matchit`. Por `multipart`: `multer`, `encoding_rs`, `spin` |
| `tokio` | servicio | red, tiempo y semáforos | `mio`, `socket2`, `libc` |
| `rav1e` | ataques, solo con la feature `av1` | comprimir en AV1 para medir | no entra en la CLI ni en el servicio |

`axum` va sin sus features por defecto: el JSON se escribe a mano, y eso deja fuera `serde_json`, `serde_urlencoded` y
`tracing`.

Lista completa: `cargo tree -e normal -p traze-service` y `cargo tree -e normal -p traze-cli`.

Repetidas en `Cargo.lock`, solo como aviso: `miniz_oxide`, `windows-link` y `windows-sys`, y con `av1` también
`getrandom` y `syn`.

**Pendiente:** `rust-version` declara 1.80 y `image` 0.25.10 pide 1.88. La versión mínima real no se ha probado
(E12-T008).
