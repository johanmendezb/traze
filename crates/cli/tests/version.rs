//! `traze --version` dice de qué commit salió el binario (E14-T006).

use std::{path::Path, process::Command};

fn salida(comando: &mut Command) -> Option<String> {
    let s = comando.output().ok()?;
    s.status
        .success()
        .then(|| String::from_utf8_lossy(&s.stdout).trim().to_string())
}

#[test]
fn version_con_commit_y_fecha() {
    let v = salida(Command::new(env!("CARGO_BIN_EXE_traze")).arg("--version")).unwrap();
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // Con `.git` en la raíz tiene que salir el commit actual; sin él, se dice que no se sabe.
    let esperado = if raiz.join(".git").exists() {
        let git = salida(Command::new("git").arg("-C").arg(&raiz).args([
            "log",
            "-1",
            "--abbrev=12",
            "--date=short",
            "--format=%h %cd",
        ]))
        .unwrap();
        let fecha = git.split(' ').nth(1).unwrap();
        assert_eq!(
            (fecha.len(), fecha.matches('-').count()),
            (10, 2),
            "{fecha}"
        );
        git
    } else {
        "commit desconocido".into()
    };
    assert_eq!(
        v,
        format!("traze {} ({esperado})", env!("CARGO_PKG_VERSION"))
    );
}
