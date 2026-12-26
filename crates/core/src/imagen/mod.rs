//! API de alto nivel para imágenes (JPEG, PNG y WebP con el crate `image`).

pub(crate) mod ciega;

pub use ciega::{
    detectar_ciego_forzado, detectar_ciego_rgb, geometria_completa, suaves_ciegos_sin_busqueda,
    umbral_ciego, CONTENIDOS_MAXIMOS, GEOMETRIAS_CIEGAS,
};

use ciega::{Lector, Ventanas};

use crate::{
    acusar::{self, Codigo},
    afin::Afin,
    carga::{IdContenido, VersionAlgoritmo},
    color, ecc, espectro,
    espectro::{Correlador, Ensanchado},
    llaves::LlaveCliente,
    mascara::Reparto,
    proyectiva::Proyectiva,
    registro::{self, Geometria},
    remuestreo::{redimensionar_plano, Nucleo},
    Acusado, Deteccion, Error, Modo, PlanoY, Resultado, TokenComprador,
};

/// Máximo de geometrías que prueba el registro contra el original con cada llave y versión. El
/// umbral se corrige siempre por este máximo, se prueben o no todas.
pub(crate) const GEOMETRIAS_MAXIMAS: usize = 4096;
/// Desplazamientos que explora la búsqueda con la llave cuando el registro no basta.
const DESPLAZAMIENTOS: usize = 2048;

/// Umbral de acusación del modo informado al probar `llaves` llaves.
pub fn umbral(llaves: usize) -> f64 {
    ecc::umbral(hipotesis(llaves))
}

/// El modo informado también prueba las geometrías que encuentra la plantilla sin el original.
fn hipotesis(llaves: usize) -> usize {
    let ciegas = VersionAlgoritmo::CIEGAS_CONTADAS * GEOMETRIAS_CIEGAS;
    llaves.saturating_mul(VersionAlgoritmo::CONTADAS * GEOMETRIAS_MAXIMAS + ciegas)
}

/// Detecta sobre imágenes decodificadas. `llaves` son la activa y las anteriores del cliente.
/// `contenidos` son los identificadores de los originales que podrían haber dado esta copia: uno
/// solo en el modo informado (el de `original`), uno o más en el ciego.
pub fn detectar(
    sospechosa: &image::DynamicImage,
    original: Option<&image::DynamicImage>,
    modo: Modo,
    contenidos: &[IdContenido],
    llaves: &[LlaveCliente],
) -> Resultado<Deteccion> {
    let mal = |m: &str| Err(Error::FormatoInvalido(m.into()));
    if llaves.is_empty() {
        return mal("falta al menos una llave");
    }
    if contenidos.is_empty() {
        return mal("falta el identificador de contenido");
    }
    match (modo, original) {
        (Modo::Informado, None) => mal("el modo informado necesita el original"),
        (Modo::Informado, _) if contenidos.len() > 1 => {
            mal("el modo informado compara con un solo contenido")
        }
        (Modo::Informado, Some(o)) => Ok(detectar_informado_rgb(
            &sospechosa.to_rgb8(),
            &o.to_rgb8(),
            &contenidos[0],
            llaves,
        )),
        (Modo::Ciego, _) if contenidos.len() > CONTENIDOS_MAXIMOS => Err(Error::Limite(format!(
            "el modo ciego admite hasta {CONTENIDOS_MAXIMOS} contenidos candidatos"
        ))),
        (Modo::Ciego, _) => Ok(detectar_ciego_rgb(
            &sospechosa.to_rgb8(),
            contenidos,
            llaves,
        )),
    }
}

/// Con qué hipótesis se obtuvo un puntaje.
pub(crate) struct Prueba {
    pub version: VersionAlgoritmo,
    pub(crate) llave: LlaveCliente,
    pub contenido: IdContenido,
    pub(crate) geometria: Option<Geometria>,
    /// Del original a la copia. En una detección ciega, en unidades de la huella y módulo el mosaico.
    pub geo: Proyectiva,
    pub(crate) foco: Option<(f64, f64)>,
    /// Correlación por posición de la palabra.
    pub(crate) suaves: Vec<f32>,
}

/// La mejor hipótesis vista, con el puntaje de las 1.024 palabras.
pub(crate) struct Hallazgo {
    pub(crate) maximo: f64,
    puntajes: Vec<f64>,
    prueba: Prueba,
}

impl Hallazgo {
    pub(crate) fn proponer(
        mejor: &mut Option<Self>,
        puntajes: Vec<f64>,
        prueba: impl FnOnce() -> Prueba,
    ) {
        let maximo = puntajes.iter().copied().fold(f64::MIN, f64::max);
        if mejor.as_ref().is_none_or(|m| maximo > m.maximo) {
            *mejor = Some(Self {
                maximo,
                puntajes,
                prueba: prueba(),
            });
        }
    }

    /// Acusa a todas las palabras de la mejor hipótesis que llegan al umbral.
    pub(crate) fn terminar(mejor: Option<Self>, umbral: f64, hipotesis: usize) -> Deteccion {
        let mut d = Deteccion {
            acusados: Vec::new(),
            puntaje_maximo: 0.0,
            umbral,
            alineacion: None,
            transformacion: None,
            foco: None,
            puntajes: Vec::new(),
        };
        let Some(m) = mejor else {
            return d;
        };
        d.puntaje_maximo = m.maximo;
        d.alineacion = m.prueba.geometria;
        d.transformacion = Some(m.prueba.geo);
        d.foco = m.prueba.foco;
        let q = &m.prueba;
        let mut acusar = |valor: usize, puntaje_sigma: f64, prob_falsa: f64| {
            d.acusados.push(Acusado {
                token: TokenComprador(valor.to_string()),
                puntaje_sigma,
                prob_falsa,
                version: q.version,
                id_llave: q.llave.id(),
                contenido: q.contenido,
            });
        };
        let mut v: Vec<(usize, f64)> = m.puntajes.iter().copied().enumerate().collect();
        v.retain(|(_, u)| *u >= umbral);
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (j, u) in &v {
            acusar(*j, *u, ecc::cota_falsa(*u, hipotesis));
        }
        if !v.is_empty() {
            let culpables: Vec<usize> = v.iter().map(|x| x.0).collect();
            let codigo = Codigo::de_llave(&q.llave, &q.contenido);
            for (j, u) in codigo.siguientes(&q.suaves, &culpables, hipotesis) {
                acusar(j, u, acusar::cota_falsa_siguiente(u, hipotesis));
            }
        }
        d.puntajes = m.puntajes;
        d
    }
}

/// Tablas de una hipótesis de versión y llave.
struct LectorInformado<'a> {
    version: VersionAlgoritmo,
    llave: &'a LlaveCliente,
    /// Píxeles del original por unidad de la huella.
    celda: usize,
    /// Reparto de cada bloque del original con la máscara de la versión.
    pesos: std::rc::Rc<Vec<Reparto>>,
    correlador: Correlador,
    codigo: Codigo,
}

/// Lo que comparte toda la detección: el original y un correlador por hipótesis de
/// versión y llave.
struct Detector<'a> {
    copia: PlanoY,
    original: PlanoY,
    lectores: Vec<LectorInformado<'a>>,
    llaves: &'a [LlaveCliente],
    contenido: &'a IdContenido,
    hipotesis: usize,
    umbral: f64,
    mejor: Option<Hallazgo>,
}

/// Correlaciones de un residuo del original, alineado a la rejilla de celdas de `c` píxeles.
pub(crate) fn suaves_en_celda(
    l: &Correlador,
    residuo: &PlanoY,
    g: Geometria,
    pesos: &[Reparto],
    ancho: usize,
    c: usize,
) -> Vec<f32> {
    if c == 1 {
        return l.suaves(residuo, g.dx, g.dy, pesos, ancho);
    }
    let (dx, dy) = (g.dx.div_ceil(c), g.dy.div_ceil(c));
    let (sx, sy) = (dx * c - g.dx, dy * c - g.dy);
    if residuo.ancho <= sx + 8 * c || residuo.alto <= sy + 8 * c {
        return vec![0.0; acusar::LONGITUD];
    }
    let r = residuo.recorte(sx, sy, residuo.ancho - sx, residuo.alto - sy);
    l.suaves(&espectro::reducir_celda(&r, c), dx, dy, pesos, ancho / c)
}

fn restar(mut a: PlanoY, b: &PlanoY) -> PlanoY {
    for (x, y) in a.datos.iter_mut().zip(&b.datos) {
        *x -= y;
    }
    a
}

impl<'a> Detector<'a> {
    fn nuevo(
        sospechosa: &image::RgbImage,
        original: &image::RgbImage,
        contenido: &'a IdContenido,
        llaves: &'a [LlaveCliente],
    ) -> Self {
        let original = color::luminancia(original);
        let pesos = |v: VersionAlgoritmo| {
            let c = v.celda(original.ancho, original.alto);
            let o = espectro::reducir_celda(&original, c);
            std::rc::Rc::new(espectro::pesos_bloque(&o, v.perfil(), 1.0))
        };
        let (viejos, nuevos) = (pesos(VersionAlgoritmo::V3), pesos(VersionAlgoritmo::V4));
        let lectores = VersionAlgoritmo::SOPORTADAS
            .iter()
            .flat_map(|v| llaves.iter().map(move |k| (*v, k)))
            .map(|(version, llave)| LectorInformado {
                version,
                llave,
                celda: version.celda(original.ancho, original.alto),
                pesos: if version == VersionAlgoritmo::V4 {
                    nuevos.clone()
                } else {
                    viejos.clone()
                },
                correlador: Correlador::nuevo(Ensanchado::de_llave(version, llave, contenido)),
                codigo: Codigo::de_llave(llave, contenido),
            })
            .collect();
        Self {
            copia: color::luminancia(sospechosa),
            original,
            lectores,
            llaves,
            contenido,
            hipotesis: hipotesis(llaves.len()),
            umbral: umbral(llaves.len()),
            mejor: None,
        }
    }

    /// Copia realineada menos el original que pasó por la misma geometría.
    fn residuo(&self, g: Geometria) -> PlanoY {
        if (g.ancho, g.alto) == (self.copia.ancho, self.copia.alto) {
            let o = self.original.recorte(g.dx, g.dy, g.ancho, g.alto);
            return restar(self.copia.clone(), &o);
        }
        let z = redimensionar_plano(&self.copia, g.ancho, g.alto, Nucleo::Triangular);
        restar(z, &registro::referencia(&self.original, &self.copia, g))
    }

    fn suaves(&self, residuo: &PlanoY, g: Geometria, c: usize) -> Vec<f32> {
        let l = &self.lectores[c];
        suaves_en_celda(
            &l.correlador,
            residuo,
            g,
            &l.pesos,
            self.original.ancho,
            l.celda,
        )
    }

    /// Prueba una geometría con todas las llaves. Cierto si alguna palabra llega al umbral.
    fn probar(&mut self, g: Geometria) -> bool {
        let residuo = self.residuo(g);
        for i in 0..self.lectores.len() {
            let suaves = self.suaves(&residuo, g, i);
            let l = &self.lectores[i];
            let Some(p) = l.codigo.puntajes(&suaves) else {
                continue;
            };
            let (sx, sy) = (
                self.copia.ancho as f64 / g.ancho as f64,
                self.copia.alto as f64 / g.alto as f64,
            );
            Hallazgo::proponer(&mut self.mejor, p, || Prueba {
                version: l.version,
                llave: l.llave.clone(),
                contenido: *self.contenido,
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
                suaves,
            });
        }
        self.mejor.as_ref().is_some_and(|m| m.maximo >= self.umbral)
    }

    /// Prueba geometrías de más a menos probable hasta que una llegue al umbral.
    fn buscar(&mut self) {
        let (cw, ch) = (self.copia.ancho, self.copia.alto);
        let (ow, oh) = (self.original.ancho, self.original.alto);
        if cw < registro::LADO_MINIMO || ch < registro::LADO_MINIMO || ow < 16 || oh < 16 {
            return;
        }
        let en = |(dx, dy): (usize, usize)| Geometria {
            dx,
            dy,
            ancho: cw,
            alto: ch,
        };
        // 1. Copia sin escala: los tres desplazamientos con menos error.
        let mapa = registro::mapa_error(&self.original, &self.copia, DESPLAZAMIENTOS);
        for (_, d) in mapa.iter().take(3) {
            if self.probar(en(*d)) {
                return;
            }
        }
        // 2. Copia entera escalada, también con ejes distintos.
        let (sx, sy) = (cw as f64 / ow as f64, ch as f64 / oh as f64);
        if (cw, ch) != (ow, oh) && (0.75..=1.34).contains(&(sx / sy)) {
            let g = Geometria {
                dx: 0,
                dy: 0,
                ancho: ow,
                alto: oh,
            };
            if self.probar(g) {
                return;
            }
        }
        // 3. Rotación, volteo, deformación y lo que no resolvió el registro: la plantilla da la
        // geometría sin mirar el original. Solo existe desde la versión 2.
        let ventanas = Ventanas::nuevas(self.copia.clone());
        let contenidos = std::slice::from_ref(self.contenido);
        for llave in self.llaves {
            let lector = Lector::nuevo(llave);
            if lector.buscar(&ventanas, contenidos, self.umbral, &mut self.mejor) {
                return;
            }
        }
        // 4. Copia sin escala en una imagen con poca estructura (plana o degradada tras JPEG),
        // donde el error no distingue desplazamientos vecinos: la propia huella hace de guía.
        if mapa.len() > 3 {
            let des: Vec<_> = mapa.iter().map(|(_, d)| *d).collect();
            let mut v: Vec<(f64, (usize, usize))> = Vec::new();
            // Con celdas de varios píxeles la copia es grande y la plantilla ya bastó o no hay señal.
            for l in self.lectores.iter().filter(|l| l.celda == 1) {
                let (c, o) = (&self.copia, &self.original);
                let p = l.correlador.explorar(c, o, &l.pesos, &des, &l.codigo);
                v.extend(p.into_iter().zip(des.iter().copied()));
            }
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (_, d) in v.iter().take(4) {
                if self.probar(en(*d)) {
                    return;
                }
            }
        }
        // 5. Recorte y escala a la vez.
        for (_, g) in registro::buscar_escala(&self.copia, &self.original)
            .into_iter()
            .take(2)
        {
            if self.probar_con_repaso(g, &[0, 1, -1]) {
                return;
            }
        }
        // 6. Lo mismo cuando el detalle es tan fino que se pierde a baja resolución.
        for (_, g) in registro::buscar_escala_espectral(&self.copia, &self.original) {
            if self.probar_con_repaso(g, &[0, 1, -1, 2, -2]) {
                return;
            }
        }
    }

    /// Prueba una geometría estimada con escala y, si no basta, repasa todos los desplazamientos con
    /// el tamaño ya fijado: el ajuste puede quedar corrido a lo largo de un degradado o en otro
    /// período de una textura.
    fn probar_con_repaso(&mut self, g: Geometria, cambios: &[isize]) -> bool {
        if self.probar(g) {
            return true;
        }
        for c in cambios {
            let ancho = g.ancho.saturating_add_signed(*c);
            let alto =
                (ancho as f64 * self.copia.alto as f64 / self.copia.ancho as f64).round() as usize;
            if ancho > self.original.ancho || alto > self.original.alto || alto == 0 || ancho == 0 {
                continue;
            }
            let z = redimensionar_plano(&self.copia, ancho, alto, Nucleo::Triangular);
            for (_, (dx, dy)) in registro::mapa_error(&self.original, &z, 2) {
                let g = Geometria {
                    dx,
                    dy,
                    ancho,
                    alto,
                };
                if self.probar(g) {
                    return true;
                }
            }
        }
        false
    }

    fn terminar(self) -> Deteccion {
        Hallazgo::terminar(self.mejor, self.umbral, self.hipotesis)
    }
}

/// Detección informada sobre RGB8. Solo recibe la copia, el original, su identificador y las
/// llaves: nada del ataque ni del comprador.
pub fn detectar_informado_rgb(
    sospechosa: &image::RgbImage,
    original: &image::RgbImage,
    contenido: &IdContenido,
    llaves: &[LlaveCliente],
) -> Deteccion {
    let mut d = Detector::nuevo(sospechosa, original, contenido, llaves);
    d.buscar();
    d.terminar()
}

/// Compara la copia con el original en rectángulos dados en vez de buscarlos. Solo sirve para medir
/// qué pasa cuando el registro falla.
pub fn detectar_informado_forzado(
    sospechosa: &image::RgbImage,
    original: &image::RgbImage,
    contenido: &IdContenido,
    llave: &LlaveCliente,
    geometrias: &[Geometria],
) -> Deteccion {
    let llaves = std::slice::from_ref(llave);
    let mut d = Detector::nuevo(sospechosa, original, contenido, llaves);
    // Un rectángulo que no cabe en el original no se puede comparar.
    let cabe = |inicio: usize, largo: usize, tope: u32| {
        largo > 0
            && inicio
                .checked_add(largo)
                .is_some_and(|f| f <= tope as usize)
    };
    let hay_copia = sospechosa.width() > 0 && sospechosa.height() > 0;
    for g in geometrias {
        if hay_copia
            && cabe(g.dx, g.ancho, original.width())
            && cabe(g.dy, g.alto, original.height())
        {
            d.probar(*g);
        }
    }
    d.terminar()
}

/// Correlaciones de la versión actual en la geometría que elige el registro sin mirar la llave. Sirve
/// para comprobar que el sigma está normalizado sobre inocentes: aquí no hay máximo sobre geometrías
/// que sesgue la muestra.
pub fn suaves_sin_busqueda(
    sospechosa: &image::RgbImage,
    original: &image::RgbImage,
    contenido: &IdContenido,
    llave: &LlaveCliente,
) -> Option<Vec<f32>> {
    let (copia, original) = (color::luminancia(sospechosa), color::luminancia(original));
    let (_, (dx, dy)) = *registro::mapa_error(&original, &copia, 1).first()?;
    let residuo = restar(
        copia.clone(),
        &original.recorte(dx, dy, copia.ancho, copia.alto),
    );
    let v = VersionAlgoritmo::ACTUAL;
    let c = v.celda(original.ancho, original.alto);
    let l = Correlador::nuevo(Ensanchado::de_llave(v, llave, contenido));
    let o = espectro::reducir_celda(&original, c);
    let pesos = espectro::pesos_bloque(&o, v.perfil(), 1.0);
    let g = Geometria {
        dx,
        dy,
        ancho: copia.ancho,
        alto: copia.alto,
    };
    Some(suaves_en_celda(&l, &residuo, g, &pesos, original.ancho, c))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{capas, carga::IdLlave, mate, rng::Rng};

    const C: IdContenido = IdContenido([1; 32]);

    fn imagen(s: u64) -> image::RgbImage {
        let mut r = Rng::con_semilla(s);
        image::RgbImage::from_fn(128, 128, |x, y| {
            let v = 100.0
                + 50.0 * ((x as f32) / 7.0).sin() * ((y as f32) / 11.0).cos()
                + 20.0 * r.uniforme() as f32;
            let v = v as u8;
            image::Rgb([v, v.saturating_add(10), v.saturating_sub(10)])
        })
    }

    #[test]
    fn detecta_y_no_acusa_en_los_casos_equivocados() {
        let o = imagen(1);
        let llave = LlaveCliente::desde_bytes([3; 32]);
        let m = capas::marcar_rgb(&o, 321, &llave, &C);
        let det = |s: &image::RgbImage, o: &image::RgbImage, c: &IdContenido, k: LlaveCliente| {
            detectar_informado_rgb(s, o, c, &[k])
        };
        let d = det(&m, &o, &C, llave.clone());
        assert_eq!(d.acusados.len(), 1);
        assert_eq!(d.acusados[0].token.0, "321");
        assert!(d.acusados[0].prob_falsa <= 1e-3);
        // Limpia, con ruido para que el residuo no sea nulo.
        let mut r = Rng::con_semilla(9);
        let mut ruidosa = o.clone();
        for v in ruidosa.iter_mut() {
            *v = v.saturating_add((r.siguiente() % 3) as u8);
        }
        assert!(det(&ruidosa, &o, &C, llave.clone()).acusados.is_empty());
        assert!(det(&o, &o, &C, llave.clone()).acusados.is_empty());
        // Otra llave, otro contenido, otro original.
        let otra = LlaveCliente::desde_bytes([4; 32]);
        assert!(det(&m, &o, &C, otra).acusados.is_empty());
        let otro = IdContenido([2; 32]);
        assert!(det(&m, &o, &otro, llave.clone()).acusados.is_empty());
        assert!(det(&m, &imagen(2), &otro, llave).acusados.is_empty());
    }

    #[test]
    fn detecta_con_llave_rotada_y_dice_cual() {
        let o = imagen(5);
        let vieja = LlaveCliente::nueva(IdLlave(1), [7; 32]);
        let activa = LlaveCliente::nueva(IdLlave(2), [8; 32]);
        let m = capas::marcar_rgb(&o, 12, &vieja, &C);
        let d = detectar_informado_rgb(&m, &o, &C, &[activa.clone(), vieja]);
        assert_eq!(d.acusados[0].token.0, "12");
        assert_eq!(d.acusados[0].id_llave, IdLlave(1));
        assert_eq!(d.acusados[0].version, VersionAlgoritmo::ACTUAL);
        assert!(d.umbral > umbral(1));
        assert!(detectar_informado_rgb(&m, &o, &C, &[activa])
            .acusados
            .is_empty());
    }

    /// El fallo de la primera versión: en una imagen plana, un registro corrido 4 píxeles invierte
    /// los coeficientes de período 8 y acusaba al comprador complementario.
    #[test]
    fn registro_corrido_no_acusa_a_otro() {
        for s in 0..40u64 {
            let mut r = Rng::con_semilla(s);
            let o = image::RgbImage::from_fn(256, 256, |_, _| {
                image::Rgb([(128.0 + mate::gauss(&mut r)).round() as u8; 3])
            });
            let llave = LlaveCliente::desde_bytes([s as u8; 32]);
            let m = color::luminancia(&capas::marcar_rgb(&o, 77, &llave, &C));
            for (dx, dy) in [(4, 0), (0, 4), (2, 2), (1, 0), (4, 4), (8, 0)] {
                let mut det = Detector::nuevo(&o, &o, &C, std::slice::from_ref(&llave));
                det.copia = m.recorte(dx, dy, 240, 240);
                det.probar(Geometria {
                    dx: 0,
                    dy: 0,
                    ancho: 240,
                    alto: 240,
                });
                let d = det.terminar();
                assert!(d.acusados.iter().all(|a| a.token.0 == "77"), "{dx} {dy}");
            }
        }
    }

    #[test]
    fn tamanos_extremos_no_entran_en_panico() {
        let k = [LlaveCliente::desde_bytes([3; 32])];
        let o = imagen(2);
        for (w, h) in [(1, 1), (7, 300), (16, 16), (17, 500), (500, 17), (300, 300)] {
            let s = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x * 7 + y * 3) as u8; 3]));
            assert!(detectar_ciego_rgb(&s, &[C], &k).acusados.is_empty());
            assert!(detectar_informado_rgb(&s, &o, &C, &k).acusados.is_empty());
            assert!(detectar_informado_rgb(&o, &s, &C, &k).acusados.is_empty());
        }
    }

    #[test]
    fn errores_tipados() {
        let o = image::DynamicImage::ImageRgb8(imagen(2));
        let k = [LlaveCliente::desde_bytes([3; 32])];
        let falla = |original, modo, c: &[IdContenido], k: &[LlaveCliente]| {
            assert!(detectar(&o, original, modo, c, k).is_err());
        };
        falla(None, Modo::Informado, &[C], &k);
        falla(Some(&o), Modo::Informado, &[C], &[]);
        falla(Some(&o), Modo::Informado, &[C, C], &k);
        falla(None, Modo::Ciego, &[], &k);
        falla(None, Modo::Ciego, &vec![C; CONTENIDOS_MAXIMOS + 1], &k);
        assert!(detectar(&o, None, Modo::Ciego, &[C], &k).is_ok());
    }
}
