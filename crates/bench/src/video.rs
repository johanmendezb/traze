//! Filas de video y corrida de una prueba. Los clips se calculan cuadro a cuadro a medida que el detector
//! los pide: ninguno se guarda entero.

use image::GrayImage;
use traze_attacks::{AtaqueVideo, Plan};
use traze_core::{
    rng::Rng,
    video::{ciego, informado, y4m::a_luma, Clip, Marcador},
    Deteccion, IdContenido, LlaveCliente, Modo, PlanoY, Resultado,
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
}

pub fn filas() -> Vec<FilaVideo> {
    use AtaqueVideo as A;
    let copia = |id: &str, n: &'static str, p: &str, a: A| FilaVideo {
        fila: Fila::de_video(id, n, p, Caso::Marcada, 1),
        ataque: Some(a),
        mezcla: MezclaVideo::Promedio,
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
        });
    }
    v
}

/// Una copia atacada que calcula solo los cuadros que se le piden.
pub struct Copia {
    video: Video,
    marcas: Vec<Marcador>,
    mezcla: MezclaVideo,
    /// Tramo de cuadros de cada copia en una mezcla por tramos.
    largo: usize,
    pub plan: Plan,
}

impl Copia {
    fn marcado(&self, i: usize, m: Option<&Marcador>) -> Vec<u8> {
        let c = self.video.cabecera();
        let mut y = Vec::new();
        self.video.y(i, &mut y);
        if let Some(m) = m {
            m.marcar_y(&mut y, c.ancho, c.alto, c.rango);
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
}

impl Clip for &Copia {
    fn cuadros(&self) -> usize {
        self.plan.cuadros.len()
    }
    fn luma(&mut self, i: usize) -> Resultado<PlanoY> {
        let g = self.plan.cuadro(i, |j| self.dar(j));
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
    Material {
        copia: Copia {
            video,
            marcas,
            mezcla: f.mezcla,
            largo,
            plan,
        },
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
        },
        parejas: informe.parejas.len(),
        correctas,
        por_residuo: informe.por_residuo,
    }
}
