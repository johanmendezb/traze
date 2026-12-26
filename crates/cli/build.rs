//! Deja en `TRAZE_VERSION` la versión con el commit y su fecha (E14-T006). La fecha es la del commit y no la
//! de compilación, para que la misma entrada dé el mismo binario. Fuera de un repositorio git también compila.

use std::{env, path::Path, process::Command};

fn git(carpeta: &Path, args: &[&str]) -> Option<String> {
    let salida = Command::new("git")
        .arg("-C")
        .arg(carpeta)
        .args(args)
        .output()
        .ok()?;
    let texto = String::from_utf8(salida.stdout).ok()?.trim().to_string();
    (salida.status.success() && !texto.is_empty()).then_some(texto)
}

/// Commit y fecha, solo si el repositorio es el de este código. Un paquete descomprimido dentro de otro
/// repositorio no debe anunciar el commit ajeno.
fn commit(raiz: &Path) -> Option<String> {
    let arriba = git(raiz, &["rev-parse", "--show-toplevel"])?;
    if Path::new(&arriba).canonicalize().ok()? != raiz.canonicalize().ok()? {
        return None;
    }
    // Sin esto cargo no vuelve a correr el guion al cambiar de commit.
    for nombre in ["HEAD", "logs/HEAD"] {
        let ruta = raiz.join(git(raiz, &["rev-parse", "--git-path", nombre])?);
        if ruta.exists() {
            println!("cargo:rerun-if-changed={}", ruta.display());
        }
    }
    git(
        raiz,
        &[
            "log",
            "-1",
            "--abbrev=12",
            "--date=short",
            "--format=%h %cd",
        ],
    )
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let manifiesto = env::var("CARGO_MANIFEST_DIR").expect("lo define cargo");
    let version = env::var("CARGO_PKG_VERSION").expect("lo define cargo");
    let commit = commit(&Path::new(&manifiesto).join("../.."))
        .unwrap_or_else(|| "commit desconocido".into());
    println!("cargo:rustc-env=TRAZE_VERSION={version} ({commit})");
}
