//! API de alto nivel para imágenes (JPEG, PNG y WebP con el crate `image`).

use crate::{
    carga::{IdContenido, VersionAlgoritmo},
    ciego, color, ecc, espectro,
    espectro::{Correlador, Ensanchado},
    llaves::LlaveCliente,
    mascara::Reparto,
    plantilla::Plantilla,
    registro::{self, Geometria},
    remuestreo::{redimensionar_plano, Nucleo},
    Acusado, Deteccion, Error, Modo, PlanoY, Resultado, TokenComprador,
};

/// Máximo de geometrías que prueba una detección con cada llave y versión. El umbral se corrige
/// siempre por este máximo, se prueben o no todas.
pub const GEOMETRIAS_MAXIMAS: usize = 4096;
/// Desplazamientos que explora la búsqueda con la llave cuando el registro no basta.
const DESPLAZAMIENTOS: usize = 2048;

/// Umbral de acusación al probar `llaves` llaves.
pub fn umbral(llaves: usize) -> f64 {
    ecc::umbral(hipotesis(llaves))
}

fn hipotesis(llaves: usize) -> usize {
    llaves * VersionAlgoritmo::SOPORTADAS.len() * GEOMETRIAS_MAXIMAS
}

/// Detecta sobre imágenes decodificadas. `llaves` son la activa y las anteriores del cliente;
/// `contenido` es el identificador del original con el que se marcó.
pub fn detectar(
    sospechosa: &image::DynamicImage,
    original: Option<&image::DynamicImage>,
    modo: Modo,
    contenido: &IdContenido,
    llaves: &[LlaveCliente],
) -> Resultado<Deteccion> {
    if llaves.is_empty() {
        return Err(Error::FormatoInvalido("falta al menos una llave".into()));
    }
    match modo {
        Modo::Ciego => Err(Error::NoImplementado("H2: detección ciega")),
        Modo::Informado => {
            let original = original.ok_or_else(|| {
                Error::FormatoInvalido("el modo informado necesita el original".into())
            })?;
            Ok(detectar_informado_rgb(
                &sospechosa.to_rgb8(),
                &original.to_rgb8(),
                contenido,
                llaves,
            ))
        }
    }
}

/// Lo que comparte toda la detección: el original, su máscara y un correlador por hipótesis de
/// versión y llave.
struct Detector<'a> {
    copia: PlanoY,
    original: PlanoY,
    pesos: Vec<Reparto>,
    correladores: Vec<(VersionAlgoritmo, &'a LlaveCliente, Correlador)>,
    hipotesis: usize,
    umbral: f64,
    /// Puntajes de las 1.024 palabras de la mejor hipótesis vista.
    mejor: Option<Hallazgo>,
}

struct Hallazgo {
    maximo: f64,
    puntajes: Vec<f64>,
    correlador: usize,
    geometria: Geometria,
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
        contenido: &IdContenido,
        llaves: &'a [LlaveCliente],
    ) -> Self {
        let original = color::luminancia(original);
        let correladores = VersionAlgoritmo::SOPORTADAS
            .iter()
            .flat_map(|v| llaves.iter().map(move |k| (*v, k)))
            .map(|(v, k)| {
                let c = Correlador::nuevo(Ensanchado::de_llave(v, k, contenido));
                (v, k, c)
            })
            .collect();
        Self {
            copia: color::luminancia(sospechosa),
            pesos: espectro::pesos_bloque(&original, 1.0),
            original,
            correladores,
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
        let c = &self.correladores[c].2;
        c.suaves(residuo, g.dx, g.dy, &self.pesos, self.original.ancho)
    }

    /// Prueba una geometría con todas las llaves. Cierto si alguna palabra llega al umbral.
    fn probar(&mut self, g: Geometria) -> bool {
        let residuo = self.residuo(g);
        for i in 0..self.correladores.len() {
            let Some(p) = ecc::puntajes(&self.suaves(&residuo, g, i)) else {
                continue;
            };
            let maximo = p.iter().copied().fold(f64::MIN, f64::max);
            if self.mejor.as_ref().map_or(true, |m| maximo > m.maximo) {
                self.mejor = Some(Hallazgo {
                    maximo,
                    puntajes: p,
                    correlador: i,
                    geometria: g,
                });
            }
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
        // 2. Copia entera escalada.
        let (sx, sy) = (cw as f64 / ow as f64, ch as f64 / oh as f64);
        if (cw, ch) != (ow, oh) && (sx / sy - 1.0).abs() < 0.03 {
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
        // 3. Copia sin escala en una imagen con poca estructura (plana o degradada tras JPEG),
        // donde el error no distingue desplazamientos vecinos: la propia huella hace de guía.
        if mapa.len() > 3 {
            let des: Vec<_> = mapa.iter().map(|(_, d)| *d).collect();
            let mut v: Vec<(f64, (usize, usize))> = Vec::new();
            for (_, _, c) in &self.correladores {
                let p = c.explorar(&self.copia, &self.original, &self.pesos, &des);
                v.extend(p.into_iter().zip(des.iter().copied()));
            }
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (_, d) in v.iter().take(4) {
                if self.probar(en(*d)) {
                    return;
                }
            }
        }
        // 4. Recorte y escala a la vez.
        for (_, g) in registro::buscar_escala(&self.copia, &self.original)
            .into_iter()
            .take(2)
        {
            if self.probar_con_repaso(g, &[0, 1, -1]) {
                return;
            }
        }
        // 5. Lo mismo cuando el detalle es tan fino que se pierde a baja resolución.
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
        let mut d = Deteccion {
            acusados: Vec::new(),
            puntaje_maximo: 0.0,
            umbral: self.umbral,
            alineacion: None,
        };
        let Some(m) = self.mejor else {
            return d;
        };
        d.puntaje_maximo = m.maximo;
        d.alineacion = Some(m.geometria);
        let (version, llave, _) = &self.correladores[m.correlador];
        for (valor, &u) in m.puntajes.iter().enumerate() {
            if u >= self.umbral {
                d.acusados.push(Acusado {
                    token: TokenComprador(valor.to_string()),
                    puntaje_sigma: u,
                    prob_falsa: ecc::cota_falsa(u, self.hipotesis),
                    version: *version,
                    id_llave: llave.id(),
                });
            }
        }
        d.acusados
            .sort_by(|a, b| b.puntaje_sigma.total_cmp(&a.puntaje_sigma));
        d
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

/// Puntaje de las 1.024 palabras en la geometría que elige el registro sin mirar la llave. Sirve
/// para comprobar que el sigma está normalizado sobre inocentes: aquí no hay máximo sobre
/// geometrías que sesgue la muestra.
pub fn puntajes_sin_busqueda(
    sospechosa: &image::RgbImage,
    original: &image::RgbImage,
    contenido: &IdContenido,
    llave: &LlaveCliente,
) -> Option<Vec<f64>> {
    let llaves = std::slice::from_ref(llave);
    let d = Detector::nuevo(sospechosa, original, contenido, llaves);
    let (_, (dx, dy)) = *registro::mapa_error(&d.original, &d.copia, 1).first()?;
    let g = Geometria {
        dx,
        dy,
        ancho: d.copia.ancho,
        alto: d.copia.alto,
    };
    ecc::puntajes(&d.suaves(&d.residuo(g), g, 0))
}

/// Geometrías que prueba como mucho una detección ciega con cada llave, versión y contenido: hasta
/// cinco ventanas, dos octavas, cuatro transformaciones y dieciséis posiciones del mosaico.
pub const GEOMETRIAS_CIEGAS: usize = 5 * 2 * 4 * 16;

/// Umbral del modo ciego con `llaves` llaves y `contenidos` candidatos.
pub fn umbral_ciego(llaves: usize, contenidos: usize) -> f64 {
    ecc::umbral(GEOMETRIAS_CIEGAS * llaves * contenidos)
}

/// Detección ciega sobre RGB8: la copia, los identificadores de contenido candidatos y las llaves.
pub fn detectar_ciego_rgb(
    sospechosa: &image::RgbImage,
    contenidos: &[IdContenido],
    llaves: &[LlaveCliente],
) -> Deteccion {
    let copia = color::luminancia(sospechosa);
    let hip = GEOMETRIAS_CIEGAS * llaves.len() * contenidos.len();
    let umbral = ecc::umbral(hip);
    let mut d = Deteccion {
        acusados: Vec::new(),
        puntaje_maximo: 0.0,
        umbral,
        alineacion: None,
    };
    let par = ciego::Parametros::default();
    for llave in llaves {
        let est = ciego::Estimador::nuevo(&Plantilla::de_llave(llave), par.clone());
        let ens: Vec<Ensanchado> = contenidos
            .iter()
            .map(|c| Ensanchado::de_llave(VersionAlgoritmo::V2, llave, c))
            .collect();
        let mitad = ciego::reducir(&copia);
        for (octava, p) in [&copia, &mitad].into_iter().enumerate() {
            if p.ancho < 32 || p.alto < 32 {
                continue;
            }
            let (w, h) = (p.ancho.min(par.ventana), p.alto.min(par.ventana));
            let (x0, y0) = ((p.ancho - w) / 2, (p.alto - h) / 2);
            let b = ciego::blanquear(&p.recorte(x0, y0, w, h));
            for g in est.estimar_ventana(&b, octava == 0) {
                let Some(s) = ciego::acumular(&b, &g.afin) else {
                    continue;
                };
                for e in &ens {
                    for k in 0..16 {
                        let Some(q) = ecc::puntajes(&s.suaves(e, k % 4, k / 4)) else {
                            continue;
                        };
                        let (m, u) = q
                            .iter()
                            .enumerate()
                            .max_by(|a, b| a.1.total_cmp(b.1))
                            .unwrap();
                        if *u > d.puntaje_maximo {
                            d.puntaje_maximo = *u;
                            if *u >= umbral {
                                d.acusados = vec![Acusado {
                                    token: TokenComprador(m.to_string()),
                                    puntaje_sigma: *u,
                                    prob_falsa: ecc::cota_falsa(*u, hip),
                                    version: VersionAlgoritmo::V2,
                                    id_llave: llave.id(),
                                }];
                            }
                        }
                    }
                }
                if !d.acusados.is_empty() {
                    return d;
                }
            }
        }
    }
    d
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
        assert_eq!(d.acusados[0].version, VersionAlgoritmo::V1);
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
            assert!(detectar_informado_rgb(&s, &o, &C, &k).acusados.is_empty());
            assert!(detectar_informado_rgb(&o, &s, &C, &k).acusados.is_empty());
        }
    }

    #[test]
    fn errores_tipados() {
        let o = image::DynamicImage::ImageRgb8(imagen(2));
        let k = [LlaveCliente::desde_bytes([3; 32])];
        assert!(detectar(&o, None, Modo::Ciego, &C, &k).is_err());
        assert!(detectar(&o, None, Modo::Informado, &C, &k).is_err());
        assert!(detectar(&o, Some(&o), Modo::Informado, &C, &[]).is_err());
    }
}
