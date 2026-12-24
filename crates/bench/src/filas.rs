//! Tabla declarativa de filas del benchmark y corrida de una prueba.

use traze_attacks::{
    aplicar_con_verdad, jpeg as recomprimir, mezclar as mezclar_copias, Ataque, Mezcla,
};
use traze_core::{
    afin::Afin, capas, imagen, registro::Geometria, rng::Rng, Deteccion, IdContenido, LlaveCliente,
    Modo, TokenComprador, VersionAlgoritmo,
};
use traze_synth::Escena;

pub const COMPRADORES: u64 = 1000;
/// Aciertos con una sola copia, y con dos o tres mezcladas.
pub const META_ACIERTOS: f64 = 0.95;
pub const META_MEZCLAS: f64 = 0.8;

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
    /// Archivo sin marca que solo lleva la plantilla de otro cliente.
    PlantillaAjena,
    /// Copia marcada, con su llave y su contenido, decodificada con una geometría equivocada. No
    /// acusar es lo normal; acusar a otro es una falsa.
    RegistroForzado,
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
    /// Contenidos candidatos que recibe el modo ciego.
    pub candidatos: usize,
    /// Copias de compradores distintos que se mezclan antes del ataque, y cómo.
    pub copias: usize,
    pub mezcla: Combina,
}

/// Cómo se combinan las copias de una fila.
#[derive(Clone, Debug, PartialEq)]
pub enum Combina {
    Con(Mezcla),
    /// En cada prueba, promedio, ponderada o regiones.
    AlAzar,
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
            candidatos: 1,
            copias: 1,
            mezcla: Combina::AlAzar,
        }
    }
    /// Fila de video: el ataque va aparte, en `video::FilaVideo`.
    pub fn de_video(
        id: &str,
        ataque: &'static str,
        parametro: &str,
        caso: Caso,
        copias: usize,
    ) -> Self {
        Self {
            copias,
            ..Self::nueva(id.into(), ataque, parametro.into(), None).caso(caso)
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
    fn con_candidatos(mut self, n: usize) -> Self {
        self.candidatos = n;
        self
    }
    fn mezclando(mut self, copias: usize, m: Combina) -> Self {
        self.copias = copias;
        self.mezcla = m;
        self
    }
    /// Meta de aciertos de la fila.
    pub fn meta(&self) -> f64 {
        if self.copias > 1 {
            META_MEZCLAS
        } else {
            META_ACIERTOS
        }
    }
    /// Las filas con muchos candidatos solo tienen sentido sin el original.
    pub fn en_modo(&self, m: Modo) -> bool {
        m == Modo::Ciego || self.candidatos == 1
    }
    /// El ataque pasa por JPEG: el criterio de precisión de la geometría no la incluye.
    pub fn con_jpeg(&self) -> bool {
        self.parametro.contains("JPEG") || self.ataque.contains("JPEG")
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
        RECORTE_50_JPEG,
        "Recorte + JPEG",
        "50 % y calidad 75",
        Ataque::Cadena(vec![recorte(50), jpeg(75)]),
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
    v.push(f(
        "recorte-esquina-50",
        "Recorte asimétrico",
        "50 % desde una esquina",
        Ataque::RecorteEsquina { fraccion: 0.5 },
    ));
    v.push(f("recorte-75", "Recorte extremo", "75 %", recorte(75)));
    v.push(f(
        "escala-anisotropa",
        "Escala anisótropa",
        "1,0× horizontal y 0,9× vertical",
        Ataque::EscalaAnisotropa {
            horizontal: 1.0,
            vertical: 0.9,
        },
    ));
    for g in [1, 3, 5] {
        v.push(f(
            &format!("rotacion-{g}"),
            "Rotación",
            &format!("±{g}°"),
            rotacion(g),
        ));
    }
    v.push(f(
        "combo-rotacion-recorte",
        "Rotación + recorte",
        "±5° y 25 %",
        Ataque::Cadena(vec![rotacion(5), recorte(25)]),
    ));
    v.push(f(
        "combo-rotacion-escala",
        "Rotación + escala",
        "±3° y 0,75×",
        Ataque::Cadena(vec![rotacion(3), escala(0.75)]),
    ));
    v.push(f(
        "geometria-al-azar",
        "Geometría continua al azar",
        "0,5 a 2× y ±5°",
        Ataque::GeometriaAlAzar {
            min: 0.5,
            max: 2.0,
            grados: 5.0,
        },
    ));
    v.push(f("volteo", "Volteo horizontal", "-", Ataque::Volteo));
    let cien = |x: Fila| x.con_candidatos(100);
    v.push(cien(f(
        "cien-ninguno",
        "100 contenidos candidatos",
        "sin ataque",
        Ataque::Ninguno,
    )));
    v.push(cien(f(
        "cien-combo-escala-jpeg",
        "100 contenidos candidatos",
        "escala 0,75× y JPEG 75",
        Ataque::Cadena(vec![escala(0.75), jpeg(75)]),
    )));
    let plana = |id, p, q| f(id, "Escena plana", p, q).en(Escena::Plana);
    v.push(plana("plana-ninguno", "sin ataque", Ataque::Ninguno));
    v.push(plana("plana-jpeg-75", "JPEG 75", jpeg(75)));
    v.extend(filas_de_mezcla());
    // `None` sortea en cada prueba un ataque de la lista.
    let sin = |id: &str, a, p: &str, q, c| Fila::nueva(id.into(), a, p.into(), q).caso(c);
    let (nada, q75) = (Some(Ataque::Ninguno), Some(jpeg(75)));
    v.extend([
        sin("limpio", "Archivo limpio", "sin marca", None, Caso::Limpia),
        sin(
            "limpio-jpeg-75",
            "Archivo limpio",
            "JPEG 75",
            q75.clone(),
            Caso::Limpia,
        ),
        sin(
            "limpio-plantilla-ajena",
            "Archivo limpio con plantilla de otra llave",
            "sin ataque",
            nada.clone(),
            Caso::PlantillaAjena,
        ),
        sin(
            "llave-equivocada",
            "Llave equivocada",
            "JPEG 75",
            q75,
            Caso::LlaveEquivocada,
        ),
        sin(
            "original-equivocado",
            "Contenido equivocado",
            "sin ataque",
            nada.clone(),
            Caso::OriginalEquivocado,
        ),
        sin(
            "registro-forzado",
            "Registro forzado a fallar",
            "corrimientos, giros y escalas al azar",
            nada.clone(),
            Caso::RegistroForzado,
        ),
        cien(sin(
            "cien-equivocados",
            "100 contenidos equivocados",
            "sin ataque",
            nada.clone(),
            Caso::OriginalEquivocado,
        )),
    ]);
    // Lo mismo sobre mezclas de tres copias, con el tipo de mezcla al azar.
    let de_tres =
        |id: &str, a, p: &str, c| sin(id, a, p, nada.clone(), c).mezclando(3, Combina::AlAzar);
    v.extend([
        de_tres(
            "mezcla-limpia",
            "Archivo limpio",
            "3 limpios mezclados",
            Caso::Limpia,
        ),
        de_tres(
            "mezcla-llave",
            "Mezcla con llave equivocada",
            "3 copias",
            Caso::LlaveEquivocada,
        ),
        de_tres(
            "mezcla-contenido",
            "Mezcla con contenido equivocado",
            "3 copias",
            Caso::OriginalEquivocado,
        ),
        de_tres(
            "mezcla-registro",
            "Mezcla con registro forzado a fallar",
            "3 copias",
            Caso::RegistroForzado,
        ),
    ]);
    v
}

fn filas_de_mezcla() -> Vec<Fila> {
    let f = |id: &str, a, p: &str, q, k, m| {
        Fila::nueva(id.into(), a, p.into(), Some(q)).mezclando(k, Combina::Con(m))
    };
    let nada = Ataque::Ninguno;
    vec![
        f(
            "mezcla-promedio-2",
            "Mezcla promedio",
            "2 copias",
            nada.clone(),
            2,
            Mezcla::Promedio,
        ),
        f(
            "mezcla-promedio-3",
            "Mezcla promedio",
            "3 copias",
            nada.clone(),
            3,
            Mezcla::Promedio,
        ),
        f(
            "mezcla-regiones-2",
            "Mezcla por regiones",
            "2 copias",
            nada.clone(),
            2,
            Mezcla::Regiones,
        ),
        f(
            "mezcla-regiones-3",
            "Mezcla por regiones",
            "3 copias",
            nada.clone(),
            3,
            Mezcla::Regiones,
        ),
        f(
            "mezcla-ponderada-3",
            "Mezcla ponderada",
            "3 copias, pesos 0,6 / 0,3 / 0,1",
            nada,
            3,
            Mezcla::Ponderada(vec![0.6, 0.3, 0.1]),
        ),
        f(
            "mezcla-jpeg",
            "Mezcla + JPEG",
            "3 copias y calidad 75",
            jpeg(75),
            3,
            Mezcla::Promedio,
        ),
        f(
            "mezcla-escala",
            "Mezcla + escala",
            "2 copias y 0,75×",
            escala(0.75),
            2,
            Mezcla::Promedio,
        ),
    ]
}

/// Se agregó después de la corrida completa de H3. Queda fuera de [`con_residuo`] para no cambiar el
/// sorteo de la fila de archivos limpios; el recorte de 25 % con JPEG ya está en él.
const RECORTE_50_JPEG: &str = "combo-recorte-50-jpeg";

fn rotacion(g: u32) -> Ataque {
    Ataque::Rotacion { grados: g as f32 }
}

/// Ataques que cambian los píxeles de un archivo limpio. Sin ataque o con solo recorte, la copia es
/// idéntica al original, el residuo es cero y no acusar es trivial: esas pruebas no miden nada.
pub fn con_residuo(filas: &[Fila]) -> Vec<Ataque> {
    filas
        .iter()
        .filter(|f| {
            f.caso == Caso::Marcada
                && f.copias == 1
                && f.escena.is_none()
                && f.candidatos == 1
                && f.id != RECORTE_50_JPEG
        })
        .filter_map(|f| f.que.clone())
        .filter(|a| {
            !matches!(
                a,
                Ataque::Ninguno | Ataque::Recorte { .. } | Ataque::RecorteEsquina { .. }
            )
        })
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
    /// Compradores reales acusados.
    pub identificados: usize,
    pub puntaje: f64,
    /// Puntaje más alto de un inocente en la hipótesis elegida.
    pub inocente: f64,
    pub umbral: f64,
    /// Error de escala (relativo) y de rotación (grados) de la geometría elegida.
    pub error: Option<(f64, f64)>,
}

/// Lo que recibe el detector en una prueba, y aparte la verdad, que solo usa el conteo.
pub struct Material {
    pub sospechosa: image::RgbImage,
    pub original: image::RgbImage,
    pub contenido: IdContenido,
    pub llave: LlaveCliente,
    /// Quiénes recibieron las copias. El primero es el de más peso en una mezcla ponderada.
    pub compradores: Vec<u64>,
    escena: usize,
    verdad: Afin,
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
    let mut compradores = vec![rng.siguiente() % COMPRADORES];
    while compradores.len() < fila.copias {
        let c = rng.siguiente() % COMPRADORES;
        if !compradores.contains(&c) {
            compradores.push(c);
        }
    }
    let mut copias: Vec<image::RgbImage> = compradores
        .iter()
        .map(|c| match fila.caso {
            // Tres limpios idénticos mezclados darían el original: cada uno pasa antes por JPEG.
            Caso::Limpia if fila.copias > 1 => {
                recomprimir(&original, 50 + (rng.siguiente() % 46) as u8)
            }
            Caso::Limpia => original.clone(),
            Caso::PlantillaAjena => capas::solo_plantilla(&original, &llave),
            _ => capas::marcar_rgb(&original, *c as u16, &llave, &contenido),
        })
        .collect();
    let copia = if copias.len() == 1 {
        copias.remove(0)
    } else {
        let mezcla = match &fila.mezcla {
            Combina::Con(m) => m.clone(),
            Combina::AlAzar => match rng.siguiente() % 3 {
                0 => Mezcla::Promedio,
                1 => Mezcla::Ponderada(vec![0.6, 0.3, 0.1]),
                _ => Mezcla::Regiones,
            },
        };
        mezclar_copias(&copias, &mezcla, &mut rng)
    };
    let ataque = fila
        .que
        .clone()
        .unwrap_or_else(|| ataques[(rng.siguiente() % ataques.len() as u64) as usize].clone());
    let (sospechosa, verdad) = aplicar_con_verdad(&copia, &ataque, &mut rng);
    match fila.caso {
        Caso::LlaveEquivocada | Caso::PlantillaAjena => llave = llave_prueba(&mut rng),
        Caso::OriginalEquivocado => {
            original = traze_synth::imagen(escena, lados.0, lados.1, &mut rng);
            contenido = IdContenido::de_bytes(original.as_raw());
        }
        Caso::Marcada | Caso::Limpia | Caso::RegistroForzado => {}
    }
    Material {
        sospechosa,
        original,
        contenido,
        llave,
        compradores,
        escena: ie,
        verdad,
    }
}

/// Una geometría al azar que no es la verdadera: corrimiento de 1 a 8 píxeles por eje y, dos de cada
/// tres veces, además un giro de 1 a 10 grados o una escala con 2 a 20 % de error.
fn geometria_mala(rng: &mut Rng) -> Afin {
    let mut paso = || (1 + rng.siguiente() % 8) as f64 * rng.signo() as f64;
    let t = [paso(), paso()];
    let (u, s) = (rng.uniforme(), rng.signo() as f64);
    let (escala, grados) = match rng.siguiente() % 3 {
        0 => (1.0, 0.0),
        1 => (1.0, s * (1.0 + 9.0 * u)),
        _ => (1.0 + s * (0.02 + 0.18 * u), 0.0),
    };
    Afin {
        t,
        ..Afin::de_partes(escala, escala, grados, false)
    }
}

fn detectar(fila: &Fila, m: &Material, modo: Modo, semilla: u64) -> Deteccion {
    let mut rng = Rng::con_semilla(semilla);
    let forzada = fila.caso == Caso::RegistroForzado;
    if modo == Modo::Informado {
        if !forzada {
            let k = std::slice::from_ref(&m.llave);
            return imagen::detectar_informado_rgb(&m.sospechosa, &m.original, &m.contenido, k);
        }
        // Con el original, la geometría es un rectángulo: se corre o se cambia de tamaño.
        let (w, h) = m.original.dimensions();
        let corto = |rng: &mut Rng| 1 + (rng.siguiente() % 8) as u32;
        let (dx, dy) = (corto(&mut rng), corto(&mut rng));
        let (ax, ay) = (corto(&mut rng) - 1, corto(&mut rng) - 1);
        let c = image::imageops::crop_imm(&m.sospechosa, dx, dy, w - 16, h - 16).to_image();
        let g = Geometria {
            dx: 0,
            dy: 0,
            ancho: (w - 16 + ax) as usize,
            alto: (h - 16 + ay) as usize,
        };
        return imagen::detectar_informado_forzado(&c, &m.original, &m.contenido, &m.llave, &[g]);
    }
    let mut contenidos = vec![m.contenido];
    // Los demás candidatos son otros archivos del catálogo; el verdadero cae en un puesto al azar.
    for _ in 1..fila.candidatos {
        contenidos.push(IdContenido::de_bytes(&rng.siguiente().to_le_bytes()));
    }
    let puesto = (rng.siguiente() % fila.candidatos as u64) as usize;
    contenidos.swap(0, puesto);
    if forzada {
        let g = [geometria_mala(&mut rng).into()];
        return imagen::detectar_ciego_forzado(&m.sospechosa, &contenidos, &m.llave, &g);
    }
    imagen::detectar_ciego_rgb(&m.sospechosa, &contenidos, std::slice::from_ref(&m.llave))
}

pub fn una_prueba(
    fila: &Fila,
    modo: Modo,
    base: u64,
    indice: u64,
    lados: (u32, u32),
    ataques: &[Ataque],
) -> Prueba {
    let m = material(fila, base, indice, lados, ataques);
    let d = detectar(fila, &m, modo, semilla_prueba(base, "candidatos", indice));
    let reales: Vec<TokenComprador> = m
        .compradores
        .iter()
        .map(|c| TokenComprador(c.to_string()))
        .collect();
    let es_verdad =
        |a: &traze_core::Acusado| reales.contains(&a.token) && a.contenido == m.contenido;
    let culpable = !fila.sin_culpable();
    let con_huella = culpable || fila.caso == Caso::RegistroForzado;
    let error = d.transformacion.filter(|_| culpable).map(|t| {
        let t = t.afin_en(0.0, 0.0);
        let giro = (t.rotacion() - m.verdad.rotacion()).rem_euclid(360.0);
        // El modo ciego mide en unidades de la huella.
        let u = if modo == Modo::Ciego {
            VersionAlgoritmo::ACTUAL.celda(lados.0 as usize, lados.1 as usize)
        } else {
            1
        };
        (
            (t.escala() / (u as f64 * m.verdad.escala()) - 1.0).abs(),
            giro.min(360.0 - giro),
        )
    });
    let falsa = d.acusados.iter().any(|a| !con_huella || !es_verdad(a));
    // En una mezcla no basta con dar con un coludido: además no se puede acusar a ningún inocente.
    let acierto =
        culpable && d.acusados.first().is_some_and(es_verdad) && !(falsa && fila.copias > 1);
    let es_inocente = |j: usize| !con_huella || !m.compradores.contains(&(j as u64));
    let inocente = (d.puntajes.iter().enumerate())
        .filter(|(j, _)| es_inocente(*j))
        .map(|(_, u)| *u)
        .fold(0.0, f64::max);
    Prueba {
        escena: m.escena,
        acierto,
        falsa,
        identificados: d
            .acusados
            .iter()
            .filter(|a| culpable && es_verdad(a))
            .count(),
        inocente,
        puntaje: d.puntaje_maximo,
        umbral: d.umbral,
        error,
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
            for modo in [Modo::Ciego, Modo::Informado] {
                if x.en_modo(modo) {
                    let p = una_prueba(x, modo, 1, 0, (256, 256), &a);
                    assert!(!p.falsa, "{}", x.id);
                    assert_eq!(p.acierto, !x.sin_culpable(), "{}", x.id);
                }
            }
        }
    }
}
