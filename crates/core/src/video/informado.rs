//! Detección de video contra el original.
//!
//! 1. Rasgo de cada cuadro del original y de una muestra de la copia.
//! 2. Geometría común a todo el clip: copia entera, o el rectángulo que da la plantilla, y de ellos el que
//!    mejor se parece al original. No se elige mirando la carga.
//! 3. Emparejamiento de cuadros (`sincronia`) y ajuste fino contra los vecinos, también cuando la copia
//!    mezcló dos cuadros seguidos.
//! 4. Se suman las correlaciones de los residuos y se normaliza una sola vez, como en el modo ciego.
//!
//! Si nada de eso alcanza el umbral se prueba el modo ciego. Todas las hipótesis cuentan.

use super::{
    ciego::{self, Lectura},
    sincronia::{distancia, emparejar, Miniatura, Rasgo},
    Clip, Parejo,
};
use crate::{
    acusar::Decodificador,
    afin::Afin,
    carga::{IdContenido, VersionAlgoritmo},
    ecc,
    espectro::{self, Correlador, Ensanchado},
    imagen::{suaves_en_celda, Hallazgo, Prueba},
    llaves::LlaveCliente,
    plantilla::TESELA,
    registro::{self, Geometria},
    remuestreo::{redimensionar_plano, Nucleo},
    Deteccion, PlanoY, Resultado,
};

/// Cuadros de la copia que se emparejan.
const MUESTRA: usize = 120;
/// Cuadros del original que se comparan como mucho; en clips más largos se salta y luego se ajusta.
const ORIGINALES: usize = 6000;
/// Residuos sumados en cada intento.
const INTENTOS: [usize; 3] = [6, 20, 40];
/// Cuadros de la copia con que se compara cada rectángulo.
const ANCLAS: usize = 5;

/// Hipótesis por llave: una geometría y tres intentos con cada versión, más las del modo ciego.
pub const HIPOTESIS: usize = INTENTOS.len() * ciego::VERSIONES.len() + ciego::HIPOTESIS;

pub fn umbral(llaves: usize) -> f64 {
    ecc::umbral(HIPOTESIS * llaves)
}

/// Lo que se halló al comparar con el original, para medir la sincronía.
#[derive(Clone, Debug, Default)]
pub struct Informe {
    /// Cuadro de la copia y cuadro del original que le toca.
    pub parejas: Vec<(usize, usize)>,
    /// La acusación salió de los residuos, sin pasar al modo ciego.
    pub por_residuo: bool,
}

struct Cotejo<'a> {
    original: &'a mut dyn Clip,
    minis: Vec<Miniatura>,
    paso: usize,
    copia: Vec<(usize, Miniatura)>,
}

fn residuo_medio(a: &PlanoY, b: &PlanoY) -> f64 {
    let s: f64 = (a.datos.iter().zip(&b.datos))
        .map(|(a, b)| ((a - b) * (a - b)) as f64)
        .sum();
    s / a.datos.len().max(1) as f64
}

/// El rectángulo del original llevado al tamaño de la copia.
fn llevar(o: &PlanoY, g: Geometria, copia: &PlanoY) -> PlanoY {
    let base = o.recorte(g.dx, g.dy, g.ancho, g.alto);
    redimensionar_plano(&base, copia.ancho, copia.alto, Nucleo::Triangular)
}

impl Cotejo<'_> {
    /// Error medio de las anclas con sus mejores cuadros del original en un rectángulo.
    fn error(&self, g: &Geometria) -> f32 {
        let o: Vec<Rasgo> = self.minis.iter().map(|m| m.rasgo_en(g)).collect();
        let n = self.copia.len().min(ANCLAS);
        (0..n)
            .map(|k| {
                let c = self.copia[(2 * k + 1) * self.copia.len() / (2 * n)]
                    .1
                    .rasgo_entero();
                o.iter().map(|o| distancia(&c, o)).fold(f32::MAX, f32::min)
            })
            .sum::<f32>()
            / n as f32
    }

    fn emparejar(&self, g: &Geometria) -> Vec<(usize, usize)> {
        let o: Vec<Rasgo> = self.minis.iter().map(|m| m.rasgo_en(g)).collect();
        let c: Vec<Rasgo> = self.copia.iter().map(|c| c.1.rasgo_entero()).collect();
        let pos: Vec<usize> = self.copia.iter().map(|c| c.0).collect();
        let v = emparejar(&c, &pos, &o, self.paso);
        pos.into_iter()
            .zip(v.iter().map(|j| j * self.paso))
            .collect()
    }

    /// Mueve los bordes del rectángulo de a un píxel mientras baje el error contra un cuadro ya emparejado.
    fn afinar(&mut self, copia: &PlanoY, j: usize, mut g: Geometria) -> Resultado<Geometria> {
        let o = self.original.luma(j)?;
        if (g.ancho, g.alto) == (o.ancho, o.alto) {
            return Ok(g);
        }
        let error = |g: Geometria| residuo_medio(&llevar(&o, g, copia), copia);
        let mut e = error(g);
        for _ in 0..12 {
            let mut cambio = false;
            for (dx, dy, dw, dh) in [
                (1, 0, 0, 0),
                (-1, 0, 0, 0),
                (0, 1, 0, 0),
                (0, -1, 0, 0),
                (0, 0, 1, 0),
                (0, 0, -1, 0),
                (0, 0, 0, 1),
                (0, 0, 0, -1),
            ] {
                let mas = |v: usize, d: isize| v.checked_add_signed(d);
                let (Some(x), Some(y), Some(w), Some(h)) = (
                    mas(g.dx, dx),
                    mas(g.dy, dy),
                    mas(g.ancho, dw),
                    mas(g.alto, dh),
                ) else {
                    continue;
                };
                // Sin escala, el tamaño es el de la copia.
                if x + w > o.ancho
                    || y + h > o.alto
                    || ((g.ancho, g.alto) == (copia.ancho, copia.alto) && (dw, dh) != (0, 0))
                {
                    continue;
                }
                let q = Geometria {
                    dx: x,
                    dy: y,
                    ancho: w,
                    alto: h,
                };
                let f = error(q);
                if f < e {
                    (g, e, cambio) = (q, f, true);
                }
            }
            if !cambio {
                break;
            }
        }
        Ok(g)
    }

    /// El cuadro del original que más se parece, entre los vecinos del emparejado, o la mezcla de dos
    /// seguidos si explica mejor la copia.
    fn referencia(&mut self, copia: &PlanoY, j: usize, g: Geometria) -> Resultado<PlanoY> {
        let r = 2 * self.paso;
        let hasta = (j + r).min(self.original.cuadros() - 1);
        let mut v = Vec::new();
        for k in j.saturating_sub(r)..=hasta {
            let o = self.original.luma(k)?;
            let z = llevar(&o, g, copia);
            v.push((residuo_medio(&z, copia), o, z));
        }
        let m = (0..v.len())
            .min_by(|a, b| v[*a].0.total_cmp(&v[*b].0))
            .unwrap_or(0);
        let mut mejor = (0.9 * v[m].0, None);
        for k in [m.wrapping_sub(1), m + 1] {
            let Some(b) = v.get(k) else { continue };
            // Peso del vecino por mínimos cuadrados.
            let (mut num, mut den) = (0f64, 0f64);
            for ((c, a), b) in copia.datos.iter().zip(&v[m].2.datos).zip(&b.2.datos) {
                num += ((c - a) * (b - a)) as f64;
                den += ((b - a) * (b - a)) as f64;
            }
            let p = num / den.max(1e-9);
            let e = v[m].0 - p * num / copia.datos.len() as f64;
            if (0.05..=0.95).contains(&p) && e < mejor.0 {
                mejor = (e, Some((k, p as f32)));
            }
        }
        let mut base = std::mem::replace(&mut v[m].1, PlanoY::nuevo(0, 0));
        if let Some((k, p)) = mejor.1 {
            for (a, b) in base.datos.iter_mut().zip(&v[k].1.datos) {
                *a += p * (b - *a);
            }
        }
        Ok(base)
    }
}

/// Residuo de la copia en la rejilla del original.
fn residuo(copia: &PlanoY, original: &PlanoY, g: Geometria) -> PlanoY {
    let (mut z, o) = if (g.ancho, g.alto) == (copia.ancho, copia.alto) {
        (copia.clone(), original.recorte(g.dx, g.dy, g.ancho, g.alto))
    } else {
        (
            redimensionar_plano(copia, g.ancho, g.alto, Nucleo::Triangular),
            registro::referencia(original, copia, g),
        )
    };
    z.datos.iter_mut().zip(&o.datos).for_each(|(a, b)| *a -= b);
    z
}

/// Rectángulos posibles del original: la copia entera y los que salen de la plantilla de cada llave.
fn rectangulos(
    l: &mut Lectura,
    llaves: &[LlaveCliente],
    version: VersionAlgoritmo,
    copia: (usize, usize),
    original: (usize, usize),
) -> Resultado<Vec<Geometria>> {
    let (cw, ch) = (copia.0 as f64, copia.1 as f64);
    let (ow, oh) = original;
    let celda = version.celda(ow, oh);
    let mut v = Vec::new();
    if (0.95..=1.05).contains(&(cw / ch * oh as f64 / ow as f64)) {
        v.push(Geometria {
            dx: 0,
            dy: 0,
            ancho: ow,
            alto: oh,
        });
    }
    for k in llaves {
        for a in ciego::geometrias(l, k, version, 20)?.into_iter().take(3) {
            // De unidades de la huella a píxeles del original.
            let e = celda as f64;
            let a = a.tras(&Afin {
                m: [1.0 / e, 0.0, 0.0, 1.0 / e],
                t: [0.5 / e - 0.5; 2],
            });
            let (sx, sy) = (a.m[0], a.m[3]);
            // Los giros y los volteos los resuelve el modo ciego.
            if sx < 0.02 || sy < 0.02 || a.m[1].abs() > 0.01 * sx || a.m[2].abs() > 0.01 * sy {
                continue;
            }
            // Pegado a 1, la copia no está escalada.
            let lado = |c: f64, s: f64| {
                if (s - 1.0).abs() < 0.004 {
                    c
                } else {
                    (c / s).round()
                }
            };
            let (w, h) = (lado(cw, sx), lado(ch, sy));
            if w > ow as f64 + 2.0 || h > oh as f64 + 2.0 {
                continue;
            }
            let (w, h) = ((w as usize).min(ow), (h as usize).min(oh));
            // Borde izquierdo de la copia en el original, módulo la tesela.
            let borde = |t: f64, s: f64| ((-0.5 - t) / s + 0.5).round();
            let tesela = TESELA * celda;
            let t = tesela as f64;
            let (x0, y0) = (
                borde(a.t[0], sx).rem_euclid(t) as usize,
                borde(a.t[1], sy).rem_euclid(t) as usize,
            );
            // Un borde estimado en -1 cae al final de la tesela: se admite pegado al 0.
            let sitios = |b: usize, libre: usize| {
                let mut s: Vec<usize> = (b..=libre).step_by(tesela).collect();
                if b + 3 >= tesela {
                    s.push(0);
                }
                if (b + tesela - libre % tesela) % tesela <= 3 {
                    s.push(libre);
                }
                s
            };
            for dy in sitios(y0, oh - h) {
                for dx in sitios(x0, ow - w) {
                    v.push(Geometria {
                        dx,
                        dy,
                        ancho: w,
                        alto: h,
                    });
                }
            }
        }
    }
    Ok(v)
}

/// Detección de un clip contra el original. Recibe la copia, el original, su identificador y las llaves.
pub fn detectar(
    copia: &mut dyn Clip,
    original: &mut dyn Clip,
    contenido: &IdContenido,
    llaves: &[LlaveCliente],
) -> Resultado<(Deteccion, Informe)> {
    let contenidos = std::slice::from_ref(contenido);
    ciego::comprobar(contenidos, llaves)?;
    let (copia, original) = (&mut Parejo::nuevo(copia), &mut Parejo::nuevo(original));
    let hip = HIPOTESIS * llaves.len();
    let t = ecc::umbral(hip);
    let (mut mejor, mut informe) = (None, Informe::default());
    if copia.cuadros() > 0 && original.cuadros() > 0 {
        for v in ciego::VERSIONES {
            informe = por_residuo(copia, original, contenido, (llaves, v), t, &mut mejor)?;
            if informe.por_residuo {
                break;
            }
        }
        if !informe.por_residuo {
            ciego::buscar(
                &mut Lectura::nueva(copia),
                contenidos,
                llaves,
                t,
                &mut mejor,
            )?;
        }
    }
    Ok((Hallazgo::terminar(mejor, t, hip), informe))
}

fn por_residuo(
    copia: &mut dyn Clip,
    original: &mut dyn Clip,
    contenido: &IdContenido,
    (llaves, version): (&[LlaveCliente], VersionAlgoritmo),
    umbral: f64,
    mejor: &mut Option<Hallazgo>,
) -> Resultado<Informe> {
    let mut informe = Informe::default();
    let n = copia.cuadros();
    let (pc, po) = (copia.luma(0)?, original.luma(0)?);
    if pc.ancho.min(pc.alto).min(po.ancho.min(po.alto)) < 2 * registro::LADO_MINIMO {
        return Ok(informe);
    }
    let candidatos = rectangulos(
        &mut Lectura::nueva(copia),
        llaves,
        version,
        (pc.ancho, pc.alto),
        (po.ancho, po.alto),
    )?;
    if candidatos.is_empty() {
        return Ok(informe);
    }
    let paso = original.cuadros().div_ceil(ORIGINALES);
    let mut minis = Vec::new();
    for j in (0..original.cuadros()).step_by(paso) {
        minis.push(Miniatura::nueva(&original.luma(j)?));
    }
    let mut muestra = Vec::new();
    let m = n.min(MUESTRA);
    for i in (0..m).map(|k| (2 * k + 1) * n / (2 * m)) {
        muestra.push((i, Miniatura::nueva(&copia.luma(i)?)));
    }
    let mut c = Cotejo {
        original,
        minis,
        paso,
        copia: muestra,
    };
    let Some(g) = (candidatos.iter())
        .map(|g| (c.error(g), *g))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|x| x.1)
    else {
        return Ok(informe);
    };
    let (i, j) = c.emparejar(&g)[m / 2];
    let g = c.afinar(&copia.luma(i)?, j, g)?;
    informe.parejas = c.emparejar(&g);

    let celda = version.celda(po.ancho, po.alto);
    let lectores: Vec<_> = llaves
        .iter()
        .map(|k| {
            (
                Correlador::nuevo(Ensanchado::de_llave(version, k, contenido)),
                Decodificador::de_llave(version, k, contenido),
            )
        })
        .collect();
    let mut sumas = vec![vec![0f32; crate::acusar::LONGITUD]; llaves.len()];
    let orden = ciego::repartir(m, INTENTOS[INTENTOS.len() - 1]);
    let mut hechos = 0;
    for tope in INTENTOS {
        let tope = tope.min(orden.len());
        if tope == hechos {
            continue;
        }
        for k in &orden[hechos..tope] {
            let (i, j) = informe.parejas[*k];
            let s = copia.luma(i)?;
            let o = c.referencia(&s, j, g)?;
            let r = residuo(&s, &o, g);
            let pesos =
                espectro::pesos_bloque(&espectro::reducir_celda(&o, celda), version.perfil(), 1.0);
            // Un cuadro mal emparejado deja mucho residuo y debe pesar poco.
            let e = r.datos.iter().map(|v| (v * v) as f64).sum::<f64>() / r.datos.len() as f64;
            let peso = 1.0 / (e + 0.1) as f32;
            for ((l, _), suma) in lectores.iter().zip(&mut sumas) {
                let z = suaves_en_celda(l, &r, g, &pesos, o.ancho, celda);
                suma.iter_mut().zip(&z).for_each(|(s, z)| *s += peso * z);
            }
        }
        hechos = tope;
        for (((_, codigo), suma), llave) in lectores.iter().zip(&sumas).zip(llaves) {
            let Some(p) = codigo.puntajes(suma) else {
                continue;
            };
            let (sx, sy) = (
                pc.ancho as f64 / g.ancho as f64,
                pc.alto as f64 / g.alto as f64,
            );
            Hallazgo::proponer(mejor, p, || Prueba {
                version,
                llave: llave.clone(),
                contenido: *contenido,
                geometria: Some(g),
                geo: Afin {
                    m: [sx, 0.0, 0.0, sy],
                    t: [
                        (0.5 - g.dx as f64) * sx - 0.5,
                        (0.5 - g.dy as f64) * sy - 0.5,
                    ],
                }
                .into(),
                foco: None,
                suaves: suma.clone(),
            });
        }
        if mejor.as_ref().is_some_and(|m| m.maximo >= umbral) {
            informe.por_residuo = true;
            break;
        }
    }
    Ok(informe)
}
