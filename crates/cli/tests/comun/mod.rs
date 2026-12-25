//! Lo que comparten las pruebas que ejecutan el binario.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use traze_core::rng::Rng;
use traze_synth::Escena;

/// Carpeta temporal propia de cada prueba, que se borra al terminar.
pub struct Carpeta(PathBuf);

impl Carpeta {
    pub fn nueva(nombre: &str) -> Self {
        let p = std::env::temp_dir().join(format!("traze-{nombre}-{}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    pub fn ruta(&self, n: &str) -> PathBuf {
        self.0.join(n)
    }
    /// Llave de prueba generada por semilla.
    pub fn llave(&self, n: &str, id: u8, semilla: u64, permisos: u32) -> PathBuf {
        let mut r = Rng::con_semilla(semilla);
        let hex: String = (0..4).map(|_| format!("{:016x}", r.siguiente())).collect();
        let p = self.ruta(n);
        std::fs::write(&p, format!("{id}:{hex}\n")).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(permisos)).unwrap();
        }
        p
    }
    pub fn original(&self, n: &str, semilla: u64) -> PathBuf {
        let p = self.ruta(n);
        traze_synth::imagen(Escena::Mezcla, 320, 272, &mut Rng::con_semilla(semilla))
            .save(&p)
            .unwrap();
        p
    }
}

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn traze(args: &[&dyn AsRef<Path>], entorno: Option<&Path>) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_traze"));
    c.env_remove("TRAZE_LLAVE_ARCHIVO");
    if let Some(e) = entorno {
        c.env("TRAZE_LLAVE_ARCHIVO", e);
    }
    c.args(args.iter().map(|a| a.as_ref())).output().unwrap()
}

pub fn texto(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr)
}
