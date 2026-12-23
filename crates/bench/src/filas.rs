//! Tabla declarativa de filas del benchmark y corrida de una prueba.

use traze_attacks::{aplicar_imagen, Ataque};
use traze_core::{capas, imagen, rng::Rng, IdContenido, LlaveCliente, TokenComprador};
use traze_synth::Escena;

pub const COMPRADORES: u64 = 1000;

/// Qué se le da al detector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caso {
    /// Copia marcada, su original y su llave: debe acusar al comprador real y a nadie más.
    Marcada,
    /// El original sin marca, atacado.
    Limpia,
    /// Copia marcada con la llave de otro cliente.
    LlaveEquivocada,
    /// Copia marcada comparada con otro archivo de la misma escena, con la llave correcta.
    OriginalEquivocado,
}

pub struct Fila {
    pub id: String,
    pub ataque: &'static str,
    pub parametro: String,
    pub caso: Caso,
    /// `None`: en cada prueba, un ataque al azar de los que dejan residuo en un archivo limpio.
    pub que: Option<Ataque>,
    /// `None`: una de las seis escenas al azar.
    pub escena: Option<Escena>,
}

impl Fila {
    fn nueva(id: String, ataque: &'static str, parametro: String, que: Option<Ataque>) -> Self {
        Self {
            id,
            ataque,
            parametro,
            caso: Caso::Marcada,
            que,
            escena: None,
        }
    }
    fn caso(mut self, c: Caso) -> Self {
        self.caso = c;
        self
    }
    fn en(mut self, e: Escena) -> Self {
        self.escena = Some(e);
        self
    }
    /// Filas donde cualquier acusación es falsa: no tienen aciertos.
    pub fn sin_culpable(&self) -> bool {
        self.caso != Caso::Marcada
    }
}

fn recorte(p: u32) -> Ataque {
    Ataque::Recorte {
        fraccion: p as f32 / 100.0,
    }
}

fn escala(factor: f32) -> Ataque {
    Ataque::Escala { factor }
}

fn jpeg(calidad: u8) -> Ataque {
    Ataque::Jpeg { calidad }
}

pub fn filas() -> Vec<Fila> {
    let f = |id: &str, a, p: &str, q| Fila::nueva(id.into(), a, p.into(), Some(q));
    let mut v = vec![f("ninguno", "Sin ataque", "-", Ataque::Ninguno)];
    for p in [10, 25, 50] {
        v.push(f(
            &format!("recorte-{p}"),
            "Recorte",
            &format!("{p} %"),
            recorte(p),
        ));
    }
    for (e, t) in [(0.5, "0,5×"), (0.75, "0,75×"), (1.5, "1,5×"), (2.0, "2×")] {
        v.push(f(&format!("escala-{e}"), "Escala", t, escala(e)));
    }
    for q in [95, 85, 75, 50] {
        v.push(f(
            &format!("jpeg-{q}"),
            "JPEG",
            &format!("calidad {q}"),
            jpeg(q),
        ));
    }
    v.push(f(
        "combo-recorte-jpeg",
        "Recorte + JPEG",
        "25 % y calidad 75",
        Ataque::Cadena(vec![recorte(25), jpeg(75)]),
    ));
    v.push(f(
        "combo-escala-jpeg",
        "Escala + JPEG",
        "0,75× y calidad 75",
        Ataque::Cadena(vec![escala(0.75), jpeg(75)]),
    ));
    v.push(f(
        "combo-recorte-escala",
        "Recorte + escala",
        "25 % y 0,75×",
        Ataque::Cadena(vec![recorte(25), escala(0.75)]),
    ));
    v.push(
        f(
            "plana-ninguno",
            "Escena plana",
            "sin ataque",
            Ataque::Ninguno,
        )
        .en(Escena::Plana),
    );
    v.push(f("plana-jpeg-75", "Escena plana", "JPEG 75", jpeg(75)).en(Escena::Plana));
    v.push(
        Fila::nueva("limpio".into(), "Archivo limpio", "sin marca".into(), None).caso(Caso::Limpia),
    );
    v.push(f("limpio-jpeg-75", "Archivo limpio", "JPEG 75", jpeg(75)).caso(Caso::Limpia));
    v.push(
        f("llave-equivocada", "Llave equivocada", "JPEG 75", jpeg(75)).caso(Caso::LlaveEquivocada),
    );
    v.push(
        f(
            "original-equivocado",
            "Original equivocado",
            "sin ataque",
            Ataque::Ninguno,
        )
        .caso(Caso::OriginalEquivocado),
    );
    v
}

/// Ataques que cambian los píxeles de un archivo limpio. Sin ataque o con solo recorte, la copia es
/// idéntica al original, el residuo es cero y no acusar es trivial: esas pruebas no miden nada.
pub fn con_residuo(filas: &[Fila]) -> Vec<Ataque> {
    filas
        .iter()
        .filter(|f| f.caso == Caso::Marcada && f.escena.is_none())
        .filter_map(|f| f.que.clone())
        .filter(|a| !matches!(a, Ataque::Ninguno | Ataque::Recorte { .. }))
        .collect()
}

fn mezclar(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Semilla de una prueba: depende de (semilla base, fila, índice), no del orden de las filas.
pub fn semilla_prueba(base: u64, id: &str, indice: u64) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in id.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    mezclar(mezclar(base ^ h) ^ indice)
}

/// Llave de prueba derivada de la semilla en código (nunca escrita en archivos).
pub fn llave_prueba(rng: &mut Rng) -> LlaveCliente {
    let mut b = [0u8; 32];
    for c in b.chunks_exact_mut(8) {
        c.copy_from_slice(&rng.siguiente().to_le_bytes());
    }
    LlaveCliente::desde_bytes(b)
}

#[derive(Clone, Copy, Default)]
pub struct Prueba {
    pub escena: usize,
    pub acierto: bool,
    pub falsa: bool,
    pub puntaje: f64,
    pub umbral: f64,
}

/// Lo que recibe el detector en una prueba, y aparte la verdad, que solo usa el conteo.
pub struct Material {
    pub sospechosa: image::RgbImage,
    pub original: image::RgbImage,
    pub contenido: IdContenido,
    pub llave: LlaveCliente,
    comprador: u64,
    escena: usize,
}

pub fn material(
    fila: &Fila,
    base: u64,
    indice: u64,
    lados: (u32, u32),
    ataques: &[Ataque],
) -> Material {
    let mut rng = Rng::con_semilla(semilla_prueba(base, &fila.id, indice));
    let ie = match fila.escena {
        Some(e) => Escena::TODAS.iter().position(|x| *x == e).unwrap_or(0),
        None => (rng.siguiente() % 6) as usize,
    };
    let escena = Escena::TODAS[ie];
    let mut original = traze_synth::imagen(escena, lados.0, lados.1, &mut rng);
    let mut contenido = IdContenido::de_bytes(original.as_raw());
    let mut llave = llave_prueba(&mut rng);
    let comprador = rng.siguiente() % COMPRADORES;
    let copia = if fila.caso == Caso::Limpia {
        original.clone()
    } else {
        capas::marcar_rgb(&original, comprador as u16, &llave, &contenido)
    };
    let ataque = fila
        .que
        .clone()
        .unwrap_or_else(|| ataques[(rng.siguiente() % ataques.len() as u64) as usize].clone());
    let sospechosa = aplicar_imagen(&copia, &ataque, &mut rng);
    match fila.caso {
        Caso::LlaveEquivocada => llave = llave_prueba(&mut rng),
        Caso::OriginalEquivocado => {
            original = traze_synth::imagen(escena, lados.0, lados.1, &mut rng);
            contenido = IdContenido::de_bytes(original.as_raw());
        }
        Caso::Marcada | Caso::Limpia => {}
    }
    Material {
        sospechosa,
        original,
        contenido,
        llave,
        comprador,
        escena: ie,
    }
}

pub fn una_prueba(
    fila: &Fila,
    base: u64,
    indice: u64,
    lados: (u32, u32),
    ataques: &[Ataque],
) -> Prueba {
    let m = material(fila, base, indice, lados, ataques);
    let d = imagen::detectar_informado_rgb(
        &m.sospechosa,
        &m.original,
        &m.contenido,
        std::slice::from_ref(&m.llave),
    );
    let verdad = TokenComprador(m.comprador.to_string());
    let culpable = !fila.sin_culpable();
    Prueba {
        escena: m.escena,
        acierto: culpable && d.acusados.first().map(|a| &a.token) == Some(&verdad),
        falsa: d.acusados.iter().any(|a| !culpable || a.token != verdad),
        puntaje: d.puntaje_maximo,
        umbral: d.umbral,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn semilla_no_depende_del_orden_de_filas() {
        let s = semilla_prueba(1, "jpeg-50", 3);
        assert_eq!(s, semilla_prueba(1, "jpeg-50", 3));
        assert_ne!(s, semilla_prueba(1, "jpeg-75", 3));
        assert_ne!(s, semilla_prueba(2, "jpeg-50", 3));
    }

    #[test]
    fn identificadores_unicos() {
        let f = filas();
        let ids: std::collections::HashSet<_> = f.iter().map(|x| &x.id).collect();
        assert_eq!(ids.len(), f.len());
    }

    #[test]
    fn una_prueba_de_cada_caso() {
        let f = filas();
        let a = con_residuo(&f);
        for x in f.iter().filter(|x| x.id == "ninguno" || x.sin_culpable()) {
            let p = una_prueba(x, 1, 0, (128, 128), &a);
            assert!(!p.falsa, "{}", x.id);
            assert_eq!(p.acierto, !x.sin_culpable(), "{}", x.id);
        }
    }
}
