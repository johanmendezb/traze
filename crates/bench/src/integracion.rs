//! Filas de imagen de H6: la copia se marca y se detecta por `traze_core::archivo`, sobre los bytes, que es el
//! camino que usan la CLI y el servicio. Las filas de video de H6 están en `video::filas_codec`.

use traze_attacks::{aplicar_imagen, Ataque};
use traze_core::{
    archivo::{self, Formato, PedidoArchivo, Referencia},
    entrada::Limites,
    rng::Rng,
    IdContenido, LlaveCliente, Modo, TokenComprador,
};
use traze_synth::Escena;

use crate::filas::{
    llave_prueba, semilla_prueba, Caso, Fila, Prueba, COMPRADORES, LADOS_REALES, PERFIL,
};

/// Con qué llaves se detecta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Llaves {
    /// La que marcó.
    Misma,
    /// Solo la de otro cliente.
    DeOtroCliente,
    /// La activa es nueva y la que marcó sigue registrada como anterior.
    Rotada,
}

pub struct FilaImagen {
    pub fila: Fila,
    /// Texto visible, huella invisible y metadatos. Sin ellas, solo la huella.
    pub tres_capas: bool,
    pub ataque: Ataque,
    pub llaves: Llaves,
    pub lados: (u32, u32),
}

pub fn filas() -> Vec<FilaImagen> {
    let fila = |id: &str, a: &'static str, p: &str, caso| Fila::de_video(id, a, p, caso, 1);
    let capas = |id: &str, a: &'static str, p: &str, ataque| FilaImagen {
        fila: fila(id, a, p, Caso::Marcada),
        tres_capas: true,
        ataque,
        llaves: Llaves::Misma,
        lados: LADOS_REALES,
    };
    let llaves = |id: &str, a: &'static str, p: &str, caso, llaves| FilaImagen {
        fila: fila(id, a, p, caso),
        tres_capas: false,
        ataque: Ataque::Ninguno,
        llaves,
        lados: (crate::LADO, crate::LADO),
    };
    // La banda que quita el ataque cubre el texto visible, y volver a guardar la imagen borra los metadatos.
    let quitar = |difuminar| Ataque::QuitarBanda { difuminar };
    vec![
        capas(
            "capas-ninguno",
            "Tres capas, sin ataque",
            "-",
            Ataque::Ninguno,
        ),
        capas(
            "capas-recorte",
            "Tres capas, quitar visible y metadatos",
            "recorte de la banda",
            quitar(false),
        ),
        capas(
            "capas-difumina",
            "Tres capas, quitar visible y metadatos",
            "difuminado de la banda",
            quitar(true),
        ),
        capas(
            "capas-mensajeria",
            "Tres capas, mensajería",
            "1080x1350 a 1.280",
            PERFIL,
        ),
        llaves(
            "llave-cliente",
            "Llave de otro cliente",
            "sin ataque",
            Caso::LlaveEquivocada,
            Llaves::DeOtroCliente,
        ),
        llaves(
            "llave-rotada",
            "Llave rotada",
            "detección con la llave anterior registrada",
            Caso::Marcada,
            Llaves::Rotada,
        ),
    ]
}

/// Lo que recibe el detector en una prueba, todo en bytes de archivo, y la verdad.
struct Material {
    original: Vec<u8>,
    #[cfg_attr(not(test), allow(dead_code))]
    marcada: Vec<u8>,
    sospechosa: Vec<u8>,
    contenido: IdContenido,
    llaves: Vec<LlaveCliente>,
    comprador: u64,
    escena: usize,
}

fn png(img: image::RgbImage) -> Vec<u8> {
    let img = image::DynamicImage::ImageRgb8(img);
    archivo::codificar(&img, Formato::Png).expect("una imagen sintética se puede codificar")
}

fn pixeles(bytes: &[u8]) -> image::RgbImage {
    let img = image::load_from_memory(bytes).expect("PNG propio");
    img.to_rgb8()
}

fn material(f: &FilaImagen, base: u64, indice: u64) -> Material {
    let mut rng = Rng::con_semilla(semilla_prueba(base, &f.fila.id, indice));
    let escena = (rng.siguiente() % 6) as usize;
    let (w, h) = f.lados;
    let original = png(traze_synth::imagen(Escena::TODAS[escena], w, h, &mut rng));
    let llave = llave_prueba(&mut rng);
    let comprador = rng.siguiente() % COMPRADORES;
    let mut pedido = PedidoArchivo::nuevo(TokenComprador(comprador.to_string()));
    if f.tres_capas {
        pedido.visible = Some(format!("comprador {comprador}"));
        pedido.metadatos = true;
    }
    let m = archivo::marcar(&original, &pedido, &llave, &Limites::default())
        .expect("el pedido es válido");
    // El ataque trabaja sobre píxeles: al volver a guardar, los metadatos ya no están.
    let sospechosa = png(aplicar_imagen(&pixeles(&m.bytes), &f.ataque, &mut rng));
    let llaves = match f.llaves {
        Llaves::Misma => vec![llave],
        Llaves::DeOtroCliente => vec![llave_prueba(&mut rng)],
        Llaves::Rotada => vec![llave_prueba(&mut rng), llave],
    };
    Material {
        original,
        marcada: m.bytes,
        sospechosa,
        contenido: m.contenido,
        llaves,
        comprador,
        escena,
    }
}

pub fn una_prueba(f: &FilaImagen, modo: Modo, base: u64, indice: u64) -> Prueba {
    let m = material(f, base, indice);
    let candidatos = [m.contenido];
    let referencia = match modo {
        Modo::Informado => Referencia::Original(&m.original),
        Modo::Ciego => Referencia::Contenidos(&candidatos),
    };
    let d = archivo::detectar(&m.sospechosa, referencia, &m.llaves, &Limites::default())
        .expect("un PNG propio se puede leer");
    let culpable = !f.fila.sin_culpable();
    let token = TokenComprador(m.comprador.to_string());
    let real = |a: &traze_core::Acusado| culpable && a.token == token && a.contenido == m.contenido;
    Prueba {
        escena: m.escena,
        acierto: d.acusados.first().is_some_and(real),
        falsa: d.acusados.iter().any(|a| !real(a)),
        identificados: d.acusados.iter().filter(|a| real(a)).count(),
        puntaje: d.puntaje_maximo,
        inocente: (d.puntajes.iter().enumerate())
            .filter(|(j, _)| !culpable || *j as u64 != m.comprador)
            .map(|x| *x.1)
            .fold(0.0, f64::max),
        umbral: d.umbral,
        error: None,
        esquina: None,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use traze_core::{metadatos, visible};

    fn fila(id: &str) -> FilaImagen {
        filas().into_iter().find(|f| f.fila.id == id).unwrap()
    }

    #[test]
    fn el_ataque_quita_el_texto_visible_y_los_metadatos() {
        let f = fila("capas-recorte");
        let m = material(&f, 7, 0);
        assert!(metadatos::leer(&m.marcada).is_some());
        assert!(metadatos::leer(&m.sospechosa).is_none());
        // La misma caja que ocupó el texto al marcar.
        let mut o = pixeles(&m.original);
        let texto = format!("comprador {}", m.comprador);
        let caja = visible::escribir(&mut o, &texto, visible::Posicion::default()).unwrap();
        assert!(pixeles(&m.sospechosa).height() <= caja.y, "{caja:?}");
    }

    #[test]
    fn las_llaves_de_cada_fila() {
        let rotada = material(&fila("llave-rotada"), 7, 0);
        assert_eq!(rotada.llaves.len(), 2);
        for modo in crate::MODOS {
            let p = una_prueba(&fila("llave-rotada"), modo, 7, 0);
            assert!(p.acierto && !p.falsa, "{modo:?}");
            let p = una_prueba(&fila("llave-cliente"), modo, 7, 0);
            assert!(!p.acierto && !p.falsa, "{modo:?}");
        }
    }
}
