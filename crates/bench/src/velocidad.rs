//! Tiempos sobre 12 MP (4000x3000) en un solo hilo: el núcleo no crea hilos y aquí tampoco.

use std::hint::black_box;
use std::time::Instant;

use traze_attacks::{aplicar_imagen, Ataque};
use traze_core::{
    acusar, capas, color, espectro, imagen, rng::Rng, IdContenido, TokenComprador, VersionAlgoritmo,
};
use traze_synth::Escena;

use crate::{filas::llave_prueba, mediana};

pub struct Tiempos {
    pub embebido_ms: f64,
    /// (etapa, milisegundos)
    pub etapas: Vec<(&'static str, f64)>,
    /// (caso, ciega, informada)
    pub deteccion: Vec<(&'static str, f64, f64)>,
}

fn medir<T>(n: usize, mut f: impl FnMut() -> T) -> f64 {
    black_box(f()); // calentamiento
    let mut v: Vec<f64> = (0..n)
        .map(|_| {
            let t = Instant::now();
            black_box(f());
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    mediana(&mut v)
}

/// Con `rapido` deja fuera los archivos limpios, que agotan la búsqueda y no tienen meta.
pub fn medir_12mp(semilla: u64, rapido: bool) -> Tiempos {
    let mut rng = Rng::con_semilla(semilla);
    let rgb = traze_synth::imagen(Escena::Mezcla, 4000, 3000, &mut rng);
    let contenido = IdContenido::de_bytes(rgb.as_raw());
    let llave = llave_prueba(&mut rng);
    let pedido = capas::PedidoMarca {
        token: TokenComprador("7".into()),
        contenido,
        texto_visible: None,
        con_metadatos: false,
    };
    let din = image::DynamicImage::ImageRgb8(rgb.clone());
    // De RGB8 a RGB8: copia de entrada, luminancia, máscara, huella y suma de vuelta a RGB.
    let embebido_ms = medir(9, || capas::marcar_imagen(&din, &pedido, &llave));

    let y = color::luminancia(&rgb);
    let version = VersionAlgoritmo::ACTUAL;
    let palabra = || acusar::palabra_de(version, &llave, &contenido, 7);
    let bits = palabra();
    let nuevo = || espectro::Ensanchado::de_llave(version, &llave, &contenido);
    let ens = nuevo();
    let celda = version.celda(y.ancho, y.alto);
    let d = espectro::senal_con_celda(&y, &bits, &ens, celda);
    let etapas = vec![
        ("RGB a luminancia", medir(9, || color::luminancia(&rgb))),
        ("derivación HMAC y tabla de ensanchado", medir(9, nuevo)),
        ("palabra de Tardos del comprador", medir(9, palabra)),
        (
            "máscara por bloque",
            medir(9, || espectro::pesos_bloque(&y, version.perfil(), 1.0)),
        ),
        (
            "máscara y huella en píxeles",
            medir(9, || espectro::senal_con_celda(&y, &bits, &ens, celda)),
        ),
        (
            "suma y vuelta a RGB",
            medir(9, || color::sumar_a_luminancia(&rgb, &d)),
        ),
        (
            "SHA-256 de los 36 MB en crudo (fuera del embebido)",
            medir(3, || IdContenido::de_bytes(rgb.as_raw())),
        ),
    ];

    let marcada = capas::marcar_rgb(&rgb, 7, &llave, &contenido);
    let recorte = Ataque::Recorte { fraccion: 0.25 };
    let escala = Ataque::Escala { factor: 0.75 };
    let jpeg = Ataque::Jpeg { calidad: 75 };
    let deteccion = [
        ("sin ataque", &marcada, Ataque::Ninguno),
        ("JPEG 75", &marcada, jpeg.clone()),
        ("recorte 25 %", &marcada, recorte.clone()),
        ("escala 0,75×", &marcada, escala.clone()),
        (
            "recorte 25 % y escala 0,75×",
            &marcada,
            Ataque::Cadena(vec![recorte.clone(), escala]),
        ),
        (
            "rotación 5° y recorte 25 %",
            &marcada,
            Ataque::Cadena(vec![Ataque::Rotacion { grados: 5.0 }, recorte.clone()]),
        ),
        (
            "escala 0,75× y JPEG 75",
            &marcada,
            Ataque::Cadena(vec![Ataque::Escala { factor: 0.75 }, jpeg.clone()]),
        ),
        ("limpio con JPEG 75 (busca todo)", &rgb, jpeg.clone()),
        (
            "limpio con recorte 25 % y JPEG 75 (busca todo)",
            &rgb,
            Ataque::Cadena(vec![recorte, jpeg]),
        ),
    ]
    .into_iter()
    .filter(|c| !(rapido && c.0.starts_with("limpio")))
    .map(|(nombre, copia, ataque)| {
        let s = aplicar_imagen(copia, &ataque, &mut rng);
        let k = std::slice::from_ref(&llave);
        let ciega = medir(3, || imagen::detectar_ciego_rgb(&s, &[contenido], k));
        let informada = medir(3, || {
            imagen::detectar_informado_rgb(&s, &rgb, &contenido, k)
        });
        (nombre, ciega, informada)
    })
    .collect();
    Tiempos {
        embebido_ms,
        etapas,
        deteccion,
    }
}
