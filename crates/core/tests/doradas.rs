//! Regresión dorada (DEC-020): SHA-256 de salidas deterministas generadas por semilla, nunca
//! medios. Todo el camino usa `core::mate` en vez de las funciones de la biblioteca del sistema,
//! así que los hashes valen igual en macOS ARM y en Linux x86. Ningún caso pasa por JPEG: el
//! decodificador del crate `image` tiene caminos SIMD propios de cada arquitectura.
//!
//! Para cambiarlas a propósito: `TRAZE_ACTUALIZAR_DORADAS=1 cargo test -p traze-core --test
//! doradas`, con el motivo en el commit.

use traze_core::{
    acusar, capas, imagen, rng::Rng, sha256, IdContenido, IdLlave, LlaveCliente, VersionAlgoritmo,
};
use traze_synth::Escena;

const ANCHO: u32 = 264;
const ALTO: u32 = 200;

fn hash(img: &image::RgbImage) -> String {
    sha256::hex(&sha256::sha256(img.as_raw()))
}

fn comparar(archivo: &str, lineas: &[String]) {
    let ruta = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/doradas")
        .join(archivo);
    let texto = lineas.join("\n") + "\n";
    if std::env::var("TRAZE_ACTUALIZAR_DORADAS").is_ok_and(|v| v == "1") {
        std::fs::write(&ruta, texto).unwrap();
        return;
    }
    let guardado = std::fs::read_to_string(&ruta).unwrap_or_default();
    assert_eq!(
        guardado, texto,
        "cambió una salida determinista ({archivo})"
    );
}

fn original(i: usize) -> image::RgbImage {
    traze_synth::imagen(
        Escena::TODAS[i],
        ANCHO,
        ALTO,
        &mut Rng::con_semilla(1000 + i as u64),
    )
}

fn marcada(
    i: usize,
    v: VersionAlgoritmo,
) -> (
    image::RgbImage,
    image::RgbImage,
    LlaveCliente,
    IdContenido,
    u16,
) {
    let o = original(i);
    let mut b = [0u8; 32];
    let mut r = Rng::con_semilla(2000 + i as u64);
    b.iter_mut().for_each(|v| *v = r.siguiente() as u8);
    let llave = LlaveCliente::nueva(IdLlave(i as u8), b);
    let contenido = IdContenido::de_bytes(o.as_raw());
    let id = 100 + 150 * i as u16;
    let m = capas::marcar_con_version(&o, id, &llave, &contenido, v);
    (o, m, llave, contenido, id)
}

#[test]
fn escenas() {
    let v: Vec<String> = (0..6)
        .map(|i| format!("{} {}", Escena::TODAS[i].nombre(), hash(&original(i))))
        .collect();
    comparar("escenas.txt", &v);
}

fn embebido(v: VersionAlgoritmo, archivo: &str) {
    let l: Vec<String> = (0..6)
        .map(|i| format!("{} {}", Escena::TODAS[i].nombre(), hash(&marcada(i, v).1)))
        .collect();
    comparar(archivo, &l);
}

#[test]
fn embebido_v1() {
    embebido(VersionAlgoritmo::V1, "embebido-v1.txt");
}

#[test]
fn embebido_v2() {
    embebido(VersionAlgoritmo::V2, "embebido-v2.txt");
}

#[test]
fn embebido_v3() {
    embebido(VersionAlgoritmo::V3, "embebido-v3.txt");
}

#[test]
fn embebido_v4() {
    embebido(VersionAlgoritmo::V4, "embebido-v4.txt");
}

/// Las 1.024 palabras de Tardos de una llave: si cambia un bit, se pierde lo ya entregado.
#[test]
fn palabras_de_tardos() {
    let l: Vec<String> = (0..4u8)
        .map(|i| {
            let k = LlaveCliente::nueva(IdLlave(i), [10 + i; 32]);
            let c = IdContenido([20 + i; 32]);
            let bits: Vec<u8> = (0..1024)
                .flat_map(|j| acusar::palabra(&k, &c, j))
                .map(|v| v as u8)
                .collect();
            format!("{i} {}", sha256::hex(&sha256::sha256(&bits)))
        })
        .collect();
    comparar("tardos.txt", &l);
}

/// Los archivos de cada versión que se lee, regenerados por semilla, se detectan con el código de hoy.
#[test]
fn deteccion_de_las_versiones_vigentes() {
    for v in [VersionAlgoritmo::V3, VersionAlgoritmo::V4] {
        for i in 0..6 {
            let (o, m, llave, contenido, id) = marcada(i, v);
            let llaves = [llave];
            for d in [
                imagen::detectar_informado_rgb(&m, &o, &contenido, &llaves),
                imagen::detectar_ciego_rgb(&m, &[contenido], &llaves),
            ] {
                assert_eq!(d.acusados.len(), 1);
                assert_eq!(d.acusados[0].token.0, id.to_string());
                assert_eq!(d.acusados[0].version, v);
                assert_eq!(d.acusados[0].id_llave, IdLlave(i as u8));
            }
        }
    }
}

/// Las versiones 1 y 2 están retiradas (DEC-029): sus archivos, intactos y con la llave correcta, no acusan a
/// nadie, ni al comprador verdadero.
#[test]
fn las_versiones_retiradas_no_acusan() {
    for v in [VersionAlgoritmo::V1, VersionAlgoritmo::V2] {
        for i in 0..6 {
            let (o, m, llave, contenido, _) = marcada(i, v);
            let llaves = [llave];
            let a = imagen::detectar_informado_rgb(&m, &o, &contenido, &llaves);
            let b = imagen::detectar_ciego_rgb(&m, &[contenido], &llaves);
            assert!(a.acusados.is_empty() && b.acusados.is_empty(), "{v:?} {i}");
        }
    }
}
