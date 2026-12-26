//! Filas de video y corrida de una prueba. Los clips se calculan cuadro a cuadro a medida que el detector
//! los pide: ninguno se guarda entero.

use image::GrayImage;
use traze_attacks::{
    codec::{self, Calidad as CalidadCodec},
    AtaqueVideo, Plan,
};
use traze_core::{
    acusar::{self, Codigo, LONGITUD},
    ciego::Suma,
    espectro::Ensanchado,
    mascara::Reparto,
    metricas,
    rng::Rng,
    video::{
        ciego, informado,
        marcar::pesos_y,
        y4m::{a_luma, Cabecera, Cuadro},
        Clip, Marcador,
    },
    Deteccion, IdContenido, LlaveCliente, Modo, PlanoY, Resultado, VersionAlgoritmo,
};
use traze_synth::Video;

use crate::filas::{llave_prueba, semilla_prueba, Caso, Fila, Prueba, COMPRADORES};

/// Clips de 10 s a 30 cuadros por segundo, con tres cortes.
pub const CUADROS: usize = 300;
const CORTES: usize = 3;

/// Cómo se combinan las copias de varios compradores.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MezclaVideo {
    /// Promedio por píxel de los cuadros.
    Promedio,
    /// Cada tramo de cuadros sale de una copia. La semilla elige tramos de 1 a 30 cuadros.
    Tramos,
}

pub struct FilaVideo {
    pub fila: Fila,
    /// `None`: en cada prueba, uno al azar de los demás.
    pub ataque: Option<AtaqueVideo>,
    pub mezcla: MezclaVideo,
    /// Cuantizadores de AV1 posibles; cada prueba sortea uno. Vacío: sin AV1.
    #[cfg_attr(not(feature = "av1"), allow(dead_code))]
    pub av1: &'static [u8],
    /// Calidad del códec propio. `None`: sin él.
    pub codec: Option<CalidadCodec>,
}

pub fn filas() -> Vec<FilaVideo> {
    use AtaqueVideo as A;
    let copia = |id: &str, n: &'static str, p: &str, a: A| FilaVideo {
        fila: Fila::de_video(id, n, p, Caso::Marcada, 1),
        ataque: Some(a),
        mezcla: MezclaVideo::Promedio,
        av1: &[],
        codec: None,
    };
    let nada = || A::Cadena(Vec::new());
    let perdidos = |fraccion| A::CuadrosPerdidos { fraccion };
    let jpeg = |calidad| A::JpegPorCuadro { calidad };
    let recorte_escala = || vec![A::Recorte { fraccion: 0.25 }, A::Escala { factor: 0.75 }];
    let dura = || {
        let mut v = vec![A::Duracion { cuadros: 90 }, perdidos(0.3)];
        v.extend(recorte_escala());
        v.push(jpeg(75));
        A::Cadena(v)
    };
    let mut v = vec![
        copia("v-ninguno", "Sin ataque", "-", nada()),
        copia("v-perdidos-10", "Cuadros perdidos", "10 %", perdidos(0.1)),
        copia("v-perdidos-30", "Cuadros perdidos", "30 %", perdidos(0.3)),
        copia(
            "v-rafaga",
            "Cuadros perdidos en ráfaga",
            "1 s seguido",
            A::Rafaga { cuadros: 30 },
        ),
        copia(
            "v-ritmo-08",
            "Cambio de ritmo",
            "0,8×",
            A::CambioRitmo { factor: 0.8 },
        ),
        copia(
            "v-ritmo-125",
            "Cambio de ritmo",
            "1,25×",
            A::CambioRitmo { factor: 1.25 },
        ),
        copia(
            "v-cadencia",
            "Cambio de cuadros por segundo",
            "30 a 24",
            A::Cadencia { de: 30.0, a: 24.0 },
        ),
        copia("v-jpeg-75", "JPEG por cuadro", "75", jpeg(75)),
        copia("v-jpeg-50", "JPEG por cuadro", "50", jpeg(50)),
        copia(
            "v-duracion",
            "Recorte de duración",
            "solo 3 s del clip",
            A::Duracion { cuadros: 90 },
        ),
        copia(
            "v-recorte-escala",
            "Recorte espacial + escala",
            "25 % y 0,75×",
            A::Cadena(recorte_escala()),
        ),
        copia(
            "v-escenas",
            "Reordenamiento por escenas",
            "3 cortes permutados",
            A::Escenas,
        ),
        copia(
            "v-todo",
            "Todo junto",
            "3 s, 30 % perdidos, recorte 25 %, escala 0,75× y JPEG 75",
            dura(),
        ),
    ];
    for (id, que, m) in [
        ("promedio", "Mezcla promedio", MezclaVideo::Promedio),
        ("tramos", "Mezcla por tramos", MezclaVideo::Tramos),
    ] {
        for copias in [2, 3] {
            v.push(FilaVideo {
                fila: Fila::de_video(
                    &format!("v-mezcla-{id}-{copias}"),
                    que,
                    &format!("{copias} copias"),
                    Caso::Marcada,
                    copias,
                ),
                ataque: Some(nada()),
                mezcla: m,
                av1: &[],
                codec: None,
            });
        }
    }
    for (id, que, p, caso) in [
        (
            "v-limpio",
            "Clip limpio",
            "sin marca, ataque al azar",
            Caso::Limpia,
        ),
        (
            "v-llave",
            "Llave equivocada",
            "ataque al azar",
            Caso::LlaveEquivocada,
        ),
        (
            "v-contenido",
            "Contenido equivocado",
            "ataque al azar",
            Caso::OriginalEquivocado,
        ),
    ] {
        v.push(FilaVideo {
            fila: Fila::de_video(id, que, p, caso, 1),
            ataque: None,
            mezcla: MezclaVideo::Promedio,
            av1: &[],
            codec: None,
        });
    }
    v
}

/// Casos fuera de la tabla, para saber dónde deja de funcionar y comprobar que el benchmark puede fallar.
pub fn limites() -> Vec<FilaVideo> {
    use AtaqueVideo as A;
    let mitad = || A::Escala { factor: 0.5 };
    let chica = || A::Escala { factor: 0.75 };
    let jpeg = |calidad| A::JpegPorCuadro { calidad };
    let c = A::Cadena;
    [
        (
            "Un solo cuadro",
            "JPEG 50",
            1,
            c(vec![A::Duracion { cuadros: 1 }, jpeg(50)]),
        ),
        (
            "Un solo cuadro",
            "escala 0,75× y JPEG 75",
            1,
            c(vec![A::Duracion { cuadros: 1 }, chica(), jpeg(75)]),
        ),
        ("Escala", "0,5×", 1, mitad()),
        (
            "Escala + JPEG",
            "0,75× y calidad 50",
            1,
            c(vec![chica(), jpeg(50)]),
        ),
        (
            "Escala + JPEG",
            "0,5× y calidad 75",
            1,
            c(vec![mitad(), jpeg(75)]),
        ),
        (
            "Escala + JPEG",
            "0,5× y calidad 50",
            1,
            c(vec![mitad(), jpeg(50)]),
        ),
        (
            "Recorte + escala + JPEG",
            "75 %, 0,75× y calidad 75",
            1,
            c(vec![A::Recorte { fraccion: 0.75 }, chica(), jpeg(75)]),
        ),
        (
            "Mezcla promedio + escala + JPEG",
            "3 copias, 0,75× y calidad 75",
            3,
            c(vec![chica(), jpeg(75)]),
        ),
        (
            "Mezcla promedio + JPEG",
            "3 copias y calidad 50",
            3,
            jpeg(50),
        ),
        ("Mezcla promedio", "5 copias", 5, c(vec![])),
        ("Mezcla promedio", "8 copias", 8, c(vec![])),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (que, p, copias, a))| FilaVideo {
        fila: Fila::de_video(&format!("limite-{i}"), que, p, Caso::Marcada, copias),
        ataque: Some(a),
        mezcla: MezclaVideo::Promedio,
        av1: &[],
        codec: None,
    })
    .collect()
}

/// El códec propio sobre el clip entero. Las filas sin culpable van en calidad media. La pérdida de cuadros ocurre antes de codificar, como en una copia que
/// se vuelve a comprimir.
pub fn filas_codec() -> Vec<FilaVideo> {
    let media = CalidadCodec::Media;
    let mut v: Vec<FilaVideo> = [
        (
            "codec-alta",
            "Códec propio",
            "calidad alta",
            CalidadCodec::Alta,
            0.0,
        ),
        (
            "codec-baja",
            "Códec propio",
            "calidad baja",
            CalidadCodec::Baja,
            0.0,
        ),
        (
            "codec-perdidos",
            "Códec propio + cuadros perdidos",
            "calidad media y 10 %",
            CalidadCodec::Media,
            0.1,
        ),
    ]
    .into_iter()
    .map(|(id, que, p, calidad, fraccion)| FilaVideo {
        fila: Fila::de_video(id, que, p, Caso::Marcada, 1),
        ataque: Some(if fraccion > 0.0 {
            AtaqueVideo::CuadrosPerdidos { fraccion }
        } else {
            AtaqueVideo::Cadena(Vec::new())
        }),
        mezcla: MezclaVideo::Promedio,
        av1: &[],
        codec: Some(calidad),
    })
    .collect();
    for (id, que, caso) in [
        (
            "codec-limpio",
            "Clip limpio tras el códec propio",
            Caso::Limpia,
        ),
        (
            "codec-llave",
            "Llave equivocada tras el códec propio",
            Caso::LlaveEquivocada,
        ),
        (
            "codec-contenido",
            "Contenido equivocado tras el códec propio",
            Caso::OriginalEquivocado,
        ),
    ] {
        v.push(FilaVideo {
            fila: Fila::de_video(id, que, "calidad media", caso, 1),
            ataque: Some(AtaqueVideo::Cadena(Vec::new())),
            mezcla: MezclaVideo::Promedio,
            av1: &[],
            codec: Some(media),
        });
    }
    v
}

/// Cuantizador constante de AV1, de 0 a 255. El codificador de referencia numera de 0 a 63 y reparte ese rango casi
/// parejo: 120 es su 30, una calidad corriente de distribución, y 180 es su 45.
#[cfg(feature = "av1")]
const AV1: [u8; 2] = [120, 180];
/// Clips de 3 s: AV1 cuesta mil veces más que el resto de la prueba.
#[cfg(feature = "av1")]
const CUADROS_AV1: usize = 90;

#[cfg(feature = "av1")]
pub fn filas_av1() -> Vec<FilaVideo> {
    [
        (
            "av1-media",
            "AV1 (rav1e)",
            "calidad media (120)",
            Caso::Marcada,
            &AV1[..1],
        ),
        (
            "av1-baja",
            "AV1 (rav1e)",
            "calidad baja (180)",
            Caso::Marcada,
            &AV1[1..],
        ),
        (
            "av1-limpio",
            "Clip limpio tras AV1",
            "sin marca",
            Caso::Limpia,
            &AV1[..],
        ),
        (
            "av1-llave",
            "Llave equivocada tras AV1",
            "120 o 180",
            Caso::LlaveEquivocada,
            &AV1[..],
        ),
        (
            "av1-contenido",
            "Contenido equivocado tras AV1",
            "120 o 180",
            Caso::OriginalEquivocado,
            &AV1[..],
        ),
    ]
    .into_iter()
    .map(|(id, que, p, caso, av1)| FilaVideo {
        fila: Fila::de_video(id, que, p, caso, 1),
        ataque: Some(AtaqueVideo::Duracion {
            cuadros: CUADROS_AV1,
        }),
        mezcla: MezclaVideo::Promedio,
        av1,
        codec: None,
    })
    .collect()
}

/// Mediana de la tasa y del PSNR que deja el códec en cada cuantizador, sobre clips marcados.
#[cfg(feature = "av1")]
pub fn tasas_av1(base: u64, n: usize, lados: (usize, usize), hilos: usize) -> Vec<(u8, f64, f64)> {
    let f = filas_av1();
    (f.iter().filter(|f| f.fila.caso == Caso::Marcada))
        .map(|f| {
            let v = crate::en_paralelo(n, hilos, |i| {
                let m = material(f, base, i as u64, lados, &[]);
                let c = &m.copia;
                let s = c.fijos.len() as f64 / 30.0;
                let e: Vec<f64> = (c.fijos.iter().enumerate())
                    .map(|(k, g)| {
                        let o = c.plan.cuadro(k, |j| c.dar(j));
                        let e = o.iter().zip(g.iter());
                        e.map(|(a, b)| (*a as f64 - *b as f64).powi(2)).sum::<f64>()
                            / g.len() as f64
                    })
                    .collect();
                let ecm = e.iter().sum::<f64>() / e.len() as f64;
                (
                    c.bytes as f64 * 8e-3 / s,
                    10.0 * (255.0f64.powi(2) / ecm).log10(),
                )
            });
            let (mut a, mut b): (Vec<f64>, Vec<f64>) = v.into_iter().unzip();
            (f.av1[0], crate::mediana(&mut a), crate::mediana(&mut b))
        })
        .collect()
}

/// Una copia atacada que calcula solo los cuadros que se le piden.
pub struct Copia {
    video: Video,
    marcas: Vec<Marcador>,
    mezcla: MezclaVideo,
    /// Tramo de cuadros de cada copia en una mezcla por tramos.
    largo: usize,
    pub plan: Plan,
    /// Los cuadros ya decodificados, si pasaron por un códec entre cuadros.
    fijos: Vec<GrayImage>,
    /// Lo que ocupó el códec, en bytes.
    #[cfg_attr(not(feature = "av1"), allow(dead_code))]
    pub bytes: usize,
}

impl Copia {
    fn marcado(&self, i: usize, m: Option<&Marcador>) -> Vec<u8> {
        let c = self.video.cabecera();
        let mut y = Vec::new();
        self.video.y(i, &mut y);
        if let Some(m) = m {
            m.marcar_y(&mut y, c.ancho, c.alto, c.rango)
                .expect("el plano es el del clip");
        }
        y
    }

    fn dar(&self, i: usize) -> GrayImage {
        let c = self.video.cabecera();
        let y = match (self.marcas.len(), self.mezcla) {
            (0 | 1, _) => self.marcado(i, self.marcas.first()),
            (n, MezclaVideo::Tramos) => self.marcado(i, self.marcas.get(i / self.largo % n)),
            (n, MezclaVideo::Promedio) => {
                let mut s = vec![0u32; c.ancho * c.alto];
                for m in &self.marcas {
                    for (s, v) in s.iter_mut().zip(self.marcado(i, Some(m))) {
                        *s += v as u32;
                    }
                }
                let n = n as u32;
                s.iter().map(|s| ((s + n / 2) / n) as u8).collect()
            }
        };
        GrayImage::from_raw(c.ancho as u32, c.alto as u32, y).expect("un byte por píxel")
    }

    /// La copia entera, con su crominancia, para pasarla por un códec. Solo tras ataques que no cambian el
    /// tamaño.
    fn enteros(&self) -> (Cabecera, Vec<Cuadro>) {
        let cab = self.video.cabecera().clone();
        let v = (self.plan.cuadros.iter().enumerate())
            .map(|(k, o)| {
                let mut c = self.video.cuadro(o.a);
                let y = self.plan.cuadro(k, |j| self.dar(j));
                c.datos[..cab.ancho * cab.alto].copy_from_slice(y.as_raw());
                c
            })
            .collect();
        (cab, v)
    }

    /// Deja como copia la luma de los cuadros reconstruidos.
    fn fijar(&mut self, cuadros: Vec<Cuadro>) {
        let c = self.video.cabecera();
        let (w, h) = (c.ancho, c.alto);
        self.fijos = (cuadros.into_iter())
            .map(|mut c| {
                c.datos.truncate(w * h);
                GrayImage::from_raw(w as u32, h as u32, c.datos).expect("un byte por píxel")
            })
            .collect();
    }

    #[cfg(feature = "av1")]
    fn codificar(&mut self, cuantizador: u8) {
        let (cab, v) = self.enteros();
        let r = traze_attacks::av1::recomprimir(&cab, &v, cuantizador);
        self.bytes = r.paquetes.iter().map(Vec::len).sum();
        self.fijar(r.cuadros);
    }

    fn codificar_propio(&mut self, calidad: CalidadCodec) {
        let (cab, v) = self.enteros();
        let r = codec::recomprimir(&cab, &v, calidad, 0);
        self.fijar(r.cuadros);
    }
}

impl Clip for &Copia {
    fn cuadros(&self) -> usize {
        self.plan.cuadros.len()
    }
    fn luma(&mut self, i: usize) -> Resultado<PlanoY> {
        let nuevo;
        let g = match self.fijos.get(i) {
            Some(g) => g,
            None => {
                nuevo = self.plan.cuadro(i, |j| self.dar(j));
                &nuevo
            }
        };
        let (w, h) = (g.width() as usize, g.height() as usize);
        Ok(a_luma(g.as_raw(), w, h, self.video.cabecera().rango))
    }
}

pub struct Material {
    pub copia: Copia,
    /// Solo si no es el clip que se marcó.
    otro: Option<Video>,
    pub contenido: IdContenido,
    pub llave: LlaveCliente,
    pub compradores: Vec<u64>,
}

pub fn material(
    f: &FilaVideo,
    base: u64,
    indice: u64,
    lados: (usize, usize),
    todas: &[FilaVideo],
) -> Material {
    let mut rng = Rng::con_semilla(semilla_prueba(base, &f.fila.id, indice));
    let video = Video::nuevo(lados.0, lados.1, CUADROS, CORTES, &mut rng);
    // El identificador real es el resumen del archivo. Aquí basta con que sea único por clip.
    let mut contenido = IdContenido::de_bytes(&rng.siguiente().to_le_bytes());
    let mut llave = llave_prueba(&mut rng);
    let mut compradores: Vec<u64> = Vec::new();
    while compradores.len() < f.fila.copias {
        let c = rng.siguiente() % COMPRADORES;
        if !compradores.contains(&c) {
            compradores.push(c);
        }
    }
    let marcas = if f.fila.caso == Caso::Limpia {
        Vec::new()
    } else {
        (compradores.iter())
            .map(|c| Marcador::nuevo(*c as u16, &llave, &contenido))
            .collect()
    };
    let ataque = f.ataque.clone().unwrap_or_else(|| {
        // Un clip limpio sin cambios de píxeles es idéntico al original y no acusar sería trivial.
        let v: Vec<_> = (todas.iter())
            .filter(|t| {
                f.fila.caso != Caso::Limpia
                    || t.fila.id.contains("jpeg")
                    || t.fila.id.contains("escala")
                    || t.fila.id == "v-todo"
            })
            .filter(|t| t.fila.copias == 1)
            .filter_map(|t| t.ataque.clone())
            .collect();
        v[(rng.siguiente() % v.len() as u64) as usize].clone()
    });
    let plan = Plan::nuevo(&ataque, CUADROS, &video.inicios(), &mut rng);
    let largo = 1 + (rng.siguiente() % 30) as usize;
    let mut otro = None;
    match f.fila.caso {
        Caso::LlaveEquivocada => llave = llave_prueba(&mut rng),
        Caso::OriginalEquivocado => {
            otro = Some(Video::nuevo(lados.0, lados.1, CUADROS, CORTES, &mut rng));
            contenido = IdContenido::de_bytes(&rng.siguiente().to_le_bytes());
        }
        _ => {}
    }
    #[allow(unused_mut)]
    let mut copia = Copia {
        video,
        marcas,
        mezcla: f.mezcla,
        largo,
        plan,
        fijos: Vec::new(),
        bytes: 0,
    };
    if let Some(calidad) = f.codec {
        copia.codificar_propio(calidad);
    }
    #[cfg(feature = "av1")]
    if !f.av1.is_empty() {
        copia.codificar(f.av1[(rng.siguiente() % f.av1.len() as u64) as usize]);
    }
    Material {
        copia,
        otro,
        contenido,
        llave,
        compradores,
    }
}

impl Material {
    pub fn detectar(&self, modo: Modo) -> (Deteccion, informado::Informe) {
        let k = std::slice::from_ref(&self.llave);
        let mut copia = &self.copia;
        let r = if modo == Modo::Ciego {
            ciego::detectar(&mut copia, &[self.contenido], k).map(|d| (d, Default::default()))
        } else {
            let mut o = self.otro.as_ref().unwrap_or(&self.copia.video);
            informado::detectar(&mut copia, &mut o, &self.contenido, k)
        };
        r.expect("los clips sintéticos se pueden leer")
    }
}

/// Resultado de una prueba y, en el modo informado, cómo salió la sincronía.
#[derive(Clone, Copy, Default)]
pub struct PruebaVideo {
    pub prueba: Prueba,
    /// Cuadros emparejados y cuántos lo están con el suyo (un cuadro de margen).
    pub parejas: usize,
    pub correctas: usize,
    /// Acusado con los residuos contra el original, sin recurrir al modo ciego.
    pub por_residuo: bool,
}

pub fn una_prueba(
    f: &FilaVideo,
    modo: Modo,
    base: u64,
    indice: u64,
    lados: (usize, usize),
    todas: &[FilaVideo],
) -> PruebaVideo {
    let m = material(f, base, indice, lados, todas);
    let (d, informe) = m.detectar(modo);
    let culpable = !f.fila.sin_culpable();
    let real = |a: &traze_core::Acusado| {
        culpable && m.compradores.iter().any(|c| a.token.0 == c.to_string())
    };
    let falsa = d.acusados.iter().any(|a| !real(a));
    let correctas = (informe.parejas.iter())
        .filter(|(i, j)| m.copia.plan.cuadros[*i].principal().abs_diff(*j) <= 1)
        .count();
    PruebaVideo {
        prueba: Prueba {
            escena: 0,
            // Como en las mezclas de imagen: acusar además a un inocente anula el acierto.
            acierto: d.acusados.first().is_some_and(real) && !falsa,
            falsa,
            identificados: d.acusados.iter().filter(|a| real(a)).count(),
            puntaje: d.puntaje_maximo,
            inocente: (d.puntajes.iter().enumerate())
                .filter(|(j, _)| !culpable || !m.compradores.contains(&(*j as u64)))
                .map(|x| *x.1)
                .fold(0.0, f64::max),
            umbral: d.umbral,
            error: None,
            esquina: None,
        },
        parejas: informe.parejas.len(),
        correctas,
        por_residuo: informe.por_residuo,
    }
}

/// Cambios de la huella entre cuadros vecinos de la misma toma.
#[derive(Clone, Default)]
pub struct Parpadeo {
    /// Bloques comparados, suma del cambio relativo de amplitud y cuántos pasan de 10 %.
    bloques: f64,
    cambio: f64,
    grandes: f64,
    /// Sumas de cuadrados: huella, su cambio entre vecinos, y cambio del clip sin marcar y marcado.
    huella: f64,
    salto: f64,
    antes: f64,
    despues: f64,
}

impl Parpadeo {
    pub fn juntar(mut self, o: &Self) -> Self {
        self.bloques += o.bloques;
        self.cambio += o.cambio;
        self.grandes += o.grandes;
        self.huella += o.huella;
        self.salto += o.salto;
        self.antes += o.antes;
        self.despues += o.despues;
        self
    }
    /// Cambio medio de amplitud de un bloque, en %.
    pub fn cambio(&self) -> f64 {
        100.0 * self.cambio / self.bloques
    }
    /// Bloques cuya amplitud cambia más de 10 %, en %.
    pub fn grandes(&self) -> f64 {
        100.0 * self.grandes / self.bloques
    }
    /// Raíz del cambio de la huella sobre la raíz de la huella, en %.
    pub fn salto(&self) -> f64 {
        100.0 * (self.salto / self.huella).sqrt()
    }
    /// Cuánto sube la diferencia entre cuadros vecinos por culpa de la marca, en %.
    pub fn exceso(&self) -> f64 {
        100.0 * ((self.despues / self.antes).sqrt() - 1.0)
    }
}

#[derive(Default)]
pub struct Calidad {
    pub psnr: Vec<f64>,
    pub ssim: Vec<f64>,
    /// Cámara fija y cámara en movimiento.
    pub parpadeo: [Parpadeo; 2],
}

/// Invisibilidad y parpadeo de un clip marcado, sobre 20 pares de cuadros vecinos.
pub fn calidad(base: u64, indice: u64, lados: (usize, usize)) -> Calidad {
    let mut rng = Rng::con_semilla(semilla_prueba(base, "v-calidad", indice));
    let video = Video::nuevo(lados.0, lados.1, CUADROS, CORTES, &mut rng);
    let llave = llave_prueba(&mut rng);
    let contenido = IdContenido::de_bytes(&rng.siguiente().to_le_bytes());
    let m = Marcador::nuevo((rng.siguiente() % COMPRADORES) as u16, &llave, &contenido);
    let c = video.cabecera();
    let mut q = Calidad::default();
    let inicios = video.inicios();
    for i in (7..CUADROS).step_by(15).filter(|i| !inicios.contains(i)) {
        let par = [i - 1, i].map(|i| {
            let mut y = Vec::new();
            video.y(i, &mut y);
            let mut z = y.clone();
            m.marcar_y(&mut z, c.ancho, c.alto, c.rango)
                .expect("el plano es el del clip");
            let pesos = pesos_y(&mut y, c.ancho, c.alto, c.rango);
            (y, z, pesos)
        });
        let p = &mut q.parpadeo[!video.camara_fija(i) as usize];
        for (a, b) in par[0].2.iter().zip(&par[1].2) {
            let e = |r: &Reparto| (r.amplitud * (r.activos as f32).sqrt()) as f64;
            let d = (e(b) / e(a) - 1.0).abs();
            p.bloques += 1.0;
            p.cambio += d;
            p.grandes += (d > 0.1) as u8 as f64;
        }
        for k in 0..par[0].0.len() {
            let v = |x: &Vec<u8>| x[k] as f64;
            let (oa, ma, ob, mb) = (v(&par[0].0), v(&par[0].1), v(&par[1].0), v(&par[1].1));
            p.huella += (ma - oa).powi(2);
            p.salto += ((mb - ob) - (ma - oa)).powi(2);
            p.antes += (ob - oa).powi(2);
            p.despues += (mb - ma).powi(2);
        }
        let l = |y: &[u8]| a_luma(y, c.ancho, c.alto, c.rango);
        let (o, z) = (l(&par[1].0), l(&par[1].1));
        q.psnr.push(metricas::psnr(&o, &z).min(99.0));
        if i % 2 == 1 {
            q.ssim.push(metricas::ssim(&o, &z));
        }
    }
    q
}

/// Puntaje acumulado de un clip con llaves al azar: todos los compradores son inocentes.
#[derive(Clone, Default)]
pub struct Cola {
    pub n: f64,
    pub suma: f64,
    pub cuadrados: f64,
    pub sobre: [f64; 3],
    pub maximo: f64,
    /// Máximo en la escala con cota, la que se compara con el umbral.
    pub maximo_cota: f64,
    /// Suma de cuadrados del puntaje que resultaría de sumar un puntaje por cuadro y dividir por la raíz
    /// del número de cuadros, como si fueran independientes.
    pub ingenuo: f64,
    pub maximo_ingenuo: f64,
}

impl Cola {
    pub fn juntar(mut self, o: &Self) -> Self {
        self.n += o.n;
        self.suma += o.suma;
        self.cuadrados += o.cuadrados;
        self.ingenuo += o.ingenuo;
        (self.sobre.iter_mut().zip(o.sobre)).for_each(|(a, b)| *a += b);
        self.maximo = self.maximo.max(o.maximo);
        self.maximo_cota = self.maximo_cota.max(o.maximo_cota);
        self.maximo_ingenuo = self.maximo_ingenuo.max(o.maximo_ingenuo);
        self
    }
}

/// Coeficientes por cuadro de un clip sin atacar, marcado con una llave que no se vuelve a usar.
pub fn sumas_de_un_clip(base: u64, indice: u64, lados: (usize, usize), marcado: bool) -> Vec<Suma> {
    let mut rng = Rng::con_semilla(semilla_prueba(base, "v-cola", indice));
    let video = Video::nuevo(lados.0, lados.1, CUADROS, CORTES, &mut rng);
    let llave = llave_prueba(&mut rng);
    let c = IdContenido::de_bytes(&rng.siguiente().to_le_bytes());
    let copia = Copia {
        marcas: Vec::from_iter(marcado.then(|| Marcador::nuevo(1, &llave, &c))),
        mezcla: MezclaVideo::Promedio,
        largo: 1,
        plan: Plan::nuevo(
            &AtaqueVideo::Cadena(Vec::new()),
            CUADROS,
            &video.inicios(),
            &mut rng,
        ),
        video,
        fijos: Vec::new(),
        bytes: 0,
    };
    ciego::sumas_por_cuadro(&mut &copia, 20).expect("los clips sintéticos se pueden leer")
}

/// Puntúa esas sumas con la llave número `k`.
pub fn cola(sumas: &[Suma], base: u64, k: u64) -> Cola {
    let mut rng = Rng::con_semilla(semilla_prueba(base, "v-cola-llave", k));
    let llave = llave_prueba(&mut rng);
    let contenido = IdContenido::de_bytes(&rng.siguiente().to_le_bytes());
    let ens = Ensanchado::de_llave(VersionAlgoritmo::ACTUAL, &llave, &contenido);
    let codigo = Codigo::de_llave(&llave, &contenido);
    let mut c = Cola::default();
    let mut total = vec![0f32; LONGITUD];
    let mut por_cuadro = vec![0f64; acusar::PALABRAS];
    for s in sumas {
        let z = s.suaves(&ens, 0, 0);
        total.iter_mut().zip(&z).for_each(|(a, b)| *a += b);
        if let Some(p) = codigo.puntajes_sin_cota(&z) {
            por_cuadro.iter_mut().zip(p).for_each(|(a, b)| *a += b);
        }
    }
    let (Some(p), Some(q)) = (codigo.puntajes_sin_cota(&total), codigo.puntajes(&total)) else {
        return c;
    };
    let raiz = (sumas.len() as f64).sqrt();
    for ((u, v), i) in p.iter().zip(&q).zip(&por_cuadro) {
        let i = i / raiz;
        c.n += 1.0;
        c.suma += u;
        c.cuadrados += u * u;
        for (s, t) in c.sobre.iter_mut().zip([3.0, 4.0, 4.75]) {
            *s += (*u > t) as u8 as f64;
        }
        c.maximo = c.maximo.max(*u);
        c.maximo_cota = c.maximo_cota.max(*v);
        c.ingenuo += i * i;
        c.maximo_ingenuo = c.maximo_ingenuo.max(i);
    }
    c
}

/// Cuadros por segundo de marcar 1080p.
pub struct Velocidad {
    /// Solo marcar el plano Y ya en memoria, un hilo.
    pub marcar: f64,
    /// Leer Y4M de memoria, marcar y escribir a memoria, un hilo y todos.
    pub completo: [f64; 2],
    /// SHA-256 del clip, que `embed` calcula antes de marcar.
    pub resumen: f64,
    /// Detección de un clip marcado de 3 s y de uno limpio, a ciegas y con el original, en segundos.
    pub deteccion: [[f64; 2]; 2],
}

pub fn velocidad(base: u64, hilos: usize) -> Velocidad {
    use traze_core::{
        entrada::Limites,
        video::{
            marcar::marcar_y4m,
            y4m::{Escritor, Indexado, Lector},
        },
    };
    let mut rng = Rng::con_semilla(base);
    const N: usize = 90;
    let video = Video::nuevo(1920, 1080, N, 2, &mut rng);
    let cab = video.cabecera();
    let mut e = Escritor::nuevo(Vec::new(), cab).expect("escribir en memoria");
    for i in 0..N {
        e.escribir(&video.cuadro(i)).expect("escribir en memoria");
    }
    let clip = e.terminar().expect("escribir en memoria");
    let llave = llave_prueba(&mut rng);
    let contenido = IdContenido::de_bytes(&clip);
    let m = Marcador::nuevo(5, &llave, &contenido);
    let cps = |f: &mut dyn FnMut()| {
        f();
        let mut v: Vec<f64> = (0..5)
            .map(|_| {
                let t = std::time::Instant::now();
                f();
                N as f64 / t.elapsed().as_secs_f64()
            })
            .collect();
        crate::mediana(&mut v)
    };
    let mut cuadros: Vec<_> = (0..N).map(|i| video.cuadro(i)).collect();
    let marcar = cps(&mut || {
        for c in &mut cuadros {
            m.marcar_y(c.y_mut(cab), 1920, 1080, cab.rango)
                .expect("el cuadro es de 1080p");
        }
    });
    let mut salida = Vec::with_capacity(clip.len());
    let mut completo = |hilos| {
        cps(&mut || {
            salida.clear();
            let mut l = Lector::nuevo(&clip[..], Limites::default()).expect("clip válido");
            let mut e = Escritor::nuevo(&mut salida, cab).expect("escribir en memoria");
            marcar_y4m(&mut l, &mut e, &m, hilos).expect("clip válido");
        })
    };
    let completo = [completo(1), completo(hilos)];
    let resumen = cps(&mut || {
        std::hint::black_box(IdContenido::de_bytes(&clip));
    });
    let abrir = |b: &'static [u8]| Indexado::nuevo(std::io::Cursor::new(b), Limites::default());
    let (limpio, marcado): (&[u8], &[u8]) = (clip.leak(), salida.leak());
    let k = [llave];
    let deteccion = [marcado, limpio].map(|b| {
        let mut c = abrir(b).expect("clip válido");
        let mut o = abrir(limpio).expect("clip válido");
        let t = std::time::Instant::now();
        let d = ciego::detectar(&mut c, &[contenido], &k).expect("clip válido");
        let ciega = t.elapsed().as_secs_f64();
        assert_eq!(d.acusados.is_empty(), std::ptr::eq(b, limpio));
        let t = std::time::Instant::now();
        informado::detectar(&mut c, &mut o, &contenido, &k).expect("clip válido");
        [ciega, t.elapsed().as_secs_f64()]
    });
    Velocidad {
        marcar,
        completo,
        resumen,
        deteccion,
    }
}
