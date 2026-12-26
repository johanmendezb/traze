//! Ninguna función pública de `traze-core` entra en pánico con entradas válidas en tipo (E9-T021): tamaños
//! 0, 1 y enormes, datos más cortos que las dimensiones declaradas, índices fuera de rango y bytes rotos.
//! No se comprueba qué devuelven, salvo donde devolver algo equivocado sería peligroso.
//!
//! Cada caso corre dentro de `catch_unwind` y al final se listan todos los que fallaron.

use std::{
    io::Cursor,
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
};

use traze_core::{
    acusar, afin, archivo, capas, ciego, color, dct, ecc, entrada::Limites, espectro, imagen, json,
    llaves, mascara, mate, metadatos, metricas, plantilla::Plantilla, proyectiva::Proyectiva,
    registro::Geometria, respuesta, rng::Rng, sha256, video, visible, IdContenido, IdLlave,
    LlaveCliente, Modo, PlanoY, Resultado, TokenComprador, VersionAlgoritmo,
};

#[derive(Default)]
struct Casos(Vec<String>);

impl Casos {
    fn probar<T>(&mut self, nombre: impl Into<String>, f: impl FnOnce() -> T) {
        if catch_unwind(AssertUnwindSafe(f)).is_err() {
            self.0.push(nombre.into());
        }
    }

    fn verificar(self) {
        assert!(self.0.is_empty(), "entraron en pánico: {:#?}", self.0);
    }
}

const ENORMES: [usize; 4] = [usize::MAX, usize::MAX / 2, 1 << 40, u32::MAX as usize];
const C: IdContenido = IdContenido([3; 32]);

fn llave() -> LlaveCliente {
    LlaveCliente::nueva(IdLlave(1), [9; 32])
}

/// Planos coherentes pequeños, con datos cortos, con datos de sobra y con dimensiones imposibles.
fn planos() -> Vec<PlanoY> {
    let p = |ancho: usize, alto: usize, n: usize| PlanoY {
        ancho,
        alto,
        datos: (0..n).map(|i| (i % 251) as f32).collect(),
    };
    let mut v = vec![
        p(0, 0, 0),
        p(0, 5, 0),
        p(5, 0, 0),
        p(1, 1, 1),
        p(1, 300, 300),
        p(300, 1, 300),
        p(7, 7, 49),
        p(8, 8, 64),
        p(33, 33, 33 * 33),
        p(64, 64, 10),
        p(64, 64, 0),
        p(8, 8, 100),
        p(1400, 1400, 3),
    ];
    for e in ENORMES {
        v.push(p(e, 1, 4));
        v.push(p(1, e, 4));
        v.push(p(e, e, 0));
        v.push(p(e, 0, 0));
    }
    v
}

fn imagenes() -> Vec<image::RgbImage> {
    [
        (0, 0),
        (0, 9),
        (9, 0),
        (1, 1),
        (1, 200),
        (200, 1),
        (7, 7),
        (8, 8),
        (31, 33),
        (64, 64),
    ]
    .iter()
    .map(|&(w, h)| {
        image::RgbImage::from_fn(w, h, |x, y| {
            image::Rgb([(x * 7) as u8, (y * 11) as u8, (x + y) as u8])
        })
    })
    .collect()
}

#[test]
fn plano_color_metricas_y_remuestreo() {
    let mut c = Casos::default();
    for a in ENORMES.into_iter().chain([0, 1, 9]) {
        for b in ENORMES.into_iter().chain([0, 1, 9]) {
            c.probar(format!("PlanoY::nuevo {a}x{b}"), || PlanoY::nuevo(a, b));
        }
    }
    for p in planos() {
        let d = format!("{}x{} con {}", p.ancho, p.alto, p.datos.len());
        for (x0, y0, w, h) in [
            (0, 0, 0, 0),
            (0, 0, 1, 1),
            (3, 3, 10, 10),
            (usize::MAX, usize::MAX, usize::MAX, usize::MAX),
            (1, 1, usize::MAX, 1),
        ] {
            c.probar(format!("recorte {d} en {x0},{y0} {w}x{h}"), || {
                p.recorte(x0, y0, w, h)
            });
        }
        for (x, y) in [
            (0.0, 0.0),
            (-1.0, 0.5),
            (1e300, 1e300),
            (f64::NAN, 0.0),
            (f64::INFINITY, f64::NEG_INFINITY),
            (5.5, 5.5),
        ] {
            c.probar(format!("bicubica {d} en {x},{y}"), || {
                afin::bicubica(&p, x, y)
            });
        }
        c.probar(format!("psnr {d}"), || metricas::psnr(&p, &p));
        c.probar(format!("ssim {d}"), || metricas::ssim(&p, &p));
        c.probar(format!("psnr distintos {d}"), || {
            metricas::psnr(&p, &PlanoY::nuevo(8, 8))
        });
        c.probar(format!("ssim distintos {d}"), || {
            metricas::ssim(&PlanoY::nuevo(8, 8), &p)
        });
        c.probar(format!("reducir {d}"), || ciego::reducir(&p));
        for (cb, cr) in [(0, 0), (1, 100), (100_000, 100_000)] {
            c.probar(format!("unir {d} con {cb},{cr}"), || {
                color::unir(&p, &vec![0.0; cb], &vec![0.0; cr])
            });
        }
        for img in imagenes() {
            c.probar(
                format!("sumar_a_luminancia {d} en {:?}", img.dimensions()),
                || color::sumar_a_luminancia(&img, &p),
            );
        }
    }
    for img in imagenes() {
        let d = format!("{:?}", img.dimensions());
        c.probar(format!("separar {d}"), || color::separar(&img));
        c.probar(format!("luminancia {d}"), || color::luminancia(&img));
    }
    for (w, h, n, r) in [
        (0, 0, 0, 0),
        (0, 4, 0, 2),
        (4, 4, 16, usize::MAX),
        (4, 4, 3, 1),
        (usize::MAX, 2, 8, 1),
        (1, 1, 1, 0),
        (8, 8, 64, 100),
    ] {
        c.probar(format!("media_en_caja {w}x{h} con {n}, radio {r}"), || {
            ciego::media_en_caja(&vec![1.0; n], w, h, r)
        });
    }
    c.verificar();
}

#[test]
fn espectro_mascara_y_busqueda() {
    let mut c = Casos::default();
    let v = VersionAlgoritmo::ACTUAL;
    let ens = espectro::Ensanchado::de_llave(v, &llave(), &C);
    let bits = acusar::palabra_de(v, &llave(), &C, 7);
    let plantilla = Plantilla::de_llave(&llave(), v);
    for n_bits in [0, 1, 2, 511, 600, 1 << 20, usize::MAX] {
        c.probar(format!("con_plantilla {n_bits}"), || {
            let e = espectro::Ensanchado::con_plantilla(Rng::con_semilla(1), n_bits, &plantilla);
            espectro::senal(&PlanoY::nuevo(64, 64), &[1, -1], &e, 1.0)
        });
    }
    for tb in [0, 1, 1023, 1024, usize::MAX] {
        for n in [0, 1, 12, 13, 1000] {
            c.probar(format!("Ensanchado::activos {tb} {n}"), || {
                ens.activos(tb, n).take(100).count()
            });
            c.probar(format!("mascara::activos {tb} {n}"), || {
                mascara::activos(tb, n).take(100).count()
            });
        }
        c.probar(format!("mascara::activos {tb} enorme"), || {
            mascara::activos(tb, usize::MAX).take(100).count()
        });
    }
    let correlador = espectro::Correlador::nuevo(espectro::Ensanchado::de_llave(v, &llave(), &C));
    let pesos = espectro::pesos_bloque(&PlanoY::nuevo(64, 64), v.perfil(), 1.0);
    for p in planos() {
        let d = format!("{}x{} con {}", p.ancho, p.alto, p.datos.len());
        for fuerza in [1.0, 0.0, -1.0, f32::NAN, f32::MAX] {
            c.probar(format!("pesos_bloque {d} fuerza {fuerza}"), || {
                espectro::pesos_bloque(&p, v.perfil(), fuerza)
            });
        }
        c.probar(format!("senal {d}"), || {
            espectro::senal(&p, &bits, &ens, 1.0)
        });
        for b in [&bits[..0], &bits[..1]] {
            c.probar(format!("senal {d} con {} bits", b.len()), || {
                espectro::senal(&p, b, &ens, 1.0)
            });
        }
        for s in [0, 1, 2, 3, 1000, usize::MAX] {
            c.probar(format!("senal_con_celda {d} celda {s}"), || {
                espectro::senal_con_celda(&p, &bits, &ens, s)
            });
            c.probar(format!("senal_con_celda {d} celda {s} sin bits"), || {
                espectro::senal_con_celda(&p, &[], &ens, s)
            });
        }
        for (dx, ancho) in [(0, 64), (usize::MAX, 64), (3, 0), (0, usize::MAX)] {
            c.probar(
                format!("Correlador::suaves {d} dx {dx} ancho {ancho}"),
                || correlador.suaves(&p, dx, dx, &pesos, ancho),
            );
        }
        c.probar(format!("blanquear {d}"), || {
            let b = ciego::blanquear(&p);
            ciego::acumular(&b, &Proyectiva::IDENTIDAD, v.perfil())
        });
    }
    // Pesos que no salieron de `pesos_bloque`.
    let raros: Vec<_> = pesos
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let mut r = *r;
            r.activos = [0, 13, usize::MAX][i % 3];
            r
        })
        .collect();
    c.probar("Correlador::suaves con pesos raros", || {
        correlador.suaves(&PlanoY::nuevo(64, 64), 0, 0, &raros, 64)
    });
    c.verificar();
}

#[test]
fn estimador_y_sumas() {
    let mut c = Casos::default();
    let v = VersionAlgoritmo::ACTUAL;
    let plantilla = Plantilla::de_llave(&llave(), v);
    let ens = espectro::Ensanchado::de_llave(v, &llave(), &C);
    for n in [0, 1, 3, usize::MAX] {
        c.probar(format!("picos {n}"), || plantilla.picos(n).len());
    }
    let chica = ciego::blanquear(&PlanoY::nuevo(64, 64));
    // Cada parámetro en sus extremos, de a uno.
    for n in [0, 1, 2, usize::MAX] {
        for campo in 0..4 {
            let mut p = ciego::Parametros::default();
            match campo {
                0 => p.picos = n,
                1 => p.angulos = n,
                2 => p.candidatas = n,
                _ => p.ventana = n,
            }
            c.probar(format!("Estimador campo {campo} = {n}"), || {
                ciego::Estimador::nuevo(&plantilla, p).estimar(&chica, true)
            });
        }
    }
    for paso in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e-300, 1e300] {
        let mut p = ciego::Parametros::default();
        p.paso_ln = paso;
        c.probar(format!("Estimador paso {paso}"), || {
            ciego::Estimador::nuevo(&plantilla, p).estimar(&chica, true)
        });
    }
    let e = ciego::Estimador::nuevo(&plantilla, ciego::Parametros::default());
    // Una ventana blanqueada a la que le cambiaron los campos públicos.
    for n in [0, 1, 3, 100, usize::MAX] {
        let mut b = ciego::blanquear(&PlanoY::nuevo(64, 64));
        b.n = n;
        b.potencia.truncate(5);
        c.probar(format!("estimar con n {n} y potencia corta"), || {
            e.estimar(&b, true)
        });
    }
    for (w, h) in [(1, 1), (1, 300), (300, 1), (2, 2), (3, 17), (31, 31)] {
        let b = ciego::blanquear(&PlanoY::nuevo(w, h));
        c.probar(format!("estimar ventana {w}x{h}"), || e.estimar(&b, true));
    }
    let mut b = ciego::blanquear(&PlanoY::nuevo(64, 64));
    b.plano.datos.truncate(7);
    c.probar("estimar con plano corto", || e.estimar(&b, true));
    c.probar("acumular con plano corto", || {
        ciego::acumular(&b, &Proyectiva::IDENTIDAD, v.perfil())
    });
    let mut grande = ciego::blanquear(&PlanoY::nuevo(64, 64));
    grande.plano = PlanoY::nuevo(128, 128);
    c.probar("acumular con plano y luma distintos", || {
        ciego::acumular(&grande, &Proyectiva::IDENTIDAD, v.perfil())
    });
    c.probar("acumular_pila vacía", || {
        ciego::acumular_pila(&[], &Proyectiva::IDENTIDAD, v.perfil())
    });
    c.probar("acumular_pila de tamaños distintos", || {
        let v2 = [
            ciego::blanquear(&PlanoY::nuevo(128, 128)),
            ciego::blanquear(&PlanoY::nuevo(8, 8)),
        ];
        ciego::acumular_pila(&v2, &Proyectiva::IDENTIDAD, v.perfil())
    });
    for k in [f64::NAN, f64::INFINITY, 0.0, 1e300, -1e300] {
        let a = Proyectiva { m: [k; 9] };
        c.probar(format!("acumular geometría {k}"), || {
            ciego::acumular(&chica, &a, v.perfil())
        });
    }
    if let Some(s) = ciego::acumular(&chica, &Proyectiva::IDENTIDAD, v.perfil()) {
        for p in [0, 1, usize::MAX] {
            c.probar(format!("Suma::suaves {p}"), || s.suaves(&ens, p, p));
        }
    }
    c.verificar();
}

#[test]
fn codigo_y_umbrales() {
    let mut c = Casos::default();
    let codigo = acusar::Codigo::de_llave(&llave(), &C);
    for j in [0, 1023, 1024, 5000, usize::MAX] {
        for i in [0, 599, 600, usize::MAX] {
            c.probar(format!("valor {j} {i}"), || codigo.valor(j, i));
        }
    }
    let mut r = Rng::con_semilla(2);
    for n in [0, 1, 7, 599, 600, 601] {
        let s: Vec<f32> = (0..n).map(|_| r.signo() * 9.0).collect();
        c.probar(format!("puntajes {n}"), || codigo.puntajes(&s));
        c.probar(format!("puntajes_sin_cota {n}"), || {
            codigo.puntajes_sin_cota(&s)
        });
        c.probar(format!("ecc::puntajes {n}"), || ecc::puntajes(&s));
        for culpables in [&[][..], &[1], &[1024], &[usize::MAX, 3], &[5, 5, 5, 5]] {
            for h in [0, 1, usize::MAX] {
                c.probar(format!("siguientes {n} {culpables:?} {h}"), || {
                    codigo.siguientes(&s, culpables, h)
                });
            }
            c.probar(format!("puntajes_sin_cota_tras {n} {culpables:?}"), || {
                codigo.puntajes_sin_cota_tras(&s, culpables)
            });
        }
    }
    for h in [0, 1, usize::MAX / 3, usize::MAX] {
        c.probar(format!("ecc::umbral {h}"), || ecc::umbral(h));
        c.probar(format!("imagen::umbral {h}"), || imagen::umbral(h));
        c.probar(format!("umbral_ciego {h}"), || imagen::umbral_ciego(h, h));
        c.probar(format!("video::ciego::umbral {h}"), || {
            video::ciego::umbral(h, h)
        });
        c.probar(format!("video::informado::umbral {h}"), || {
            video::informado::umbral(h)
        });
    }
    for id in [0, 511, 1023, 1024, u16::MAX] {
        c.probar(format!("palabra {id}"), || {
            acusar::palabra(&llave(), &C, id)
        });
        c.probar(format!("palabra_de {id}"), || {
            acusar::palabra_de(VersionAlgoritmo::ACTUAL, &llave(), &C, id)
        });
        c.probar(format!("codificar_valor {id}"), || ecc::codificar_valor(id));
    }
    for m in [
        &[][..],
        &[f64::NAN],
        &[1.0],
        &[f64::INFINITY, f64::NEG_INFINITY],
    ] {
        for o in [-1.0, 0.0, 1e-3, 1.0, 2.0, f64::NAN] {
            c.probar(format!("umbral_empirico {m:?} {o}"), || {
                acusar::calibracion::umbral_empirico(m, o)
            });
        }
    }
    for w in ENORMES.into_iter().chain([0, 1]) {
        for h in ENORMES.into_iter().chain([0, 1]) {
            c.probar(format!("celda {w}x{h}"), || {
                VersionAlgoritmo::ACTUAL.celda(w, h)
            });
        }
    }
    c.verificar();
}

#[test]
fn textos_bytes_y_resumenes() {
    let mut c = Casos::default();
    let mut textos: Vec<String> = [
        "",
        "a",
        "ñ",
        "🙂",
        "{",
        "[",
        "\"",
        "\"\\",
        "\"\\u",
        "\"\\ud800\"",
        "\"\\udc00\\ud800\"",
        "\"\\u00ñ\"",
        "-",
        "1e999999",
        "{\"a\":",
        "tru",
        "  ",
        "traze-llave",
        ":",
        "1:",
        "255:00",
        "999999999999999999999:ab",
    ]
    .map(String::from)
    .to_vec();
    textos.push("ñ".repeat(32));
    textos.push(format!("a{}b", "ñ".repeat(31)));
    textos.push("🙂".repeat(16));
    textos.push("0".repeat(63));
    textos.push("0".repeat(65));
    let valido = llave().a_texto();
    for i in 0..valido.len() {
        if valido.is_char_boundary(i) {
            textos.push(valido[..i].to_string());
            textos.push(format!("{}ñ{}", &valido[..i], &valido[i..]));
        }
    }
    for t in &textos {
        let n: String = t.chars().take(20).collect();
        c.probar(format!("desde_hex {n:?}"), || IdContenido::desde_hex(t));
        c.probar(format!("desde_texto {n:?}"), || {
            LlaveCliente::desde_texto(t)
        });
        c.probar(format!("json::cadena {n:?}"), || json::cadena(t));
        c.probar(format!("de_nombre {n:?}"), || {
            archivo::Formato::de_nombre(t)
        });
        c.probar(format!("indice_de_token {n:?}"), || {
            capas::indice_de_token(&TokenComprador(t.clone()))
        });
    }
    let mut r = Rng::con_semilla(4);
    for n in [0, 1, 55, 56, 63, 64, 65, 127, 128, 1000] {
        let b: Vec<u8> = (0..n).map(|_| r.siguiente() as u8).collect();
        c.probar(format!("sha y hmac {n}"), || {
            let mut s = sha256::Hmac::nuevo(&b).firmar(&b).to_vec();
            s.extend(sha256::sha256(&b));
            let mut a = sha256::Sha256::default();
            a.agregar(&b);
            a.agregar(&[]);
            a.agregar(&b);
            s.extend(a.terminar());
            (sha256::hex(&s), IdContenido::de_bytes(&b).a_hex())
        });
    }
    for x in [0.0, 1e18, -1e300, f64::INFINITY, f64::NAN, f64::MAX] {
        c.probar(format!("seno_coseno {x}"), || mate::seno_coseno(x));
        c.probar(format!("Afin {x}"), || {
            let a = afin::Afin::de_partes(x, x, x, true);
            let _ = (a.aplicar(x, x), a.inversa(), a.tras(&a), a.volteada());
            (a.escala(), a.rotacion())
        });
        c.probar(format!("Proyectiva {x}"), || {
            let p = Proyectiva { m: [x; 9] };
            let _ = (p.aplicar(x, x), p.inversa(), p.tras(&p), p.afin_en(x, x));
            Proyectiva::de_puntos([(x, x); 4], [(x, 0.0); 4])
        });
    }
    let b = [1.0; 64];
    c.probar("dct", || (dct::directa(&b), dct::inversa(&b)));
    c.probar("iguales y rng", || {
        let mut r = Rng::con_semilla(u64::MAX);
        let _ = (r.siguiente(), r.uniforme(), r.signo(), mate::gauss(&mut r));
        llaves::iguales(&[0; 32], &[1; 32])
    });
    c.verificar();
}

/// Un archivo de cada formato, con marca y metadatos, y sus versiones truncadas y dañadas.
fn archivos() -> Vec<Vec<u8>> {
    let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(40, 24, |x, y| {
        image::Rgb([x as u8 * 3, y as u8 * 5, 7])
    }));
    let mut v = vec![Vec::new(), vec![0xff], vec![0xff, 0xd8], b"RIFF".to_vec()];
    for f in ["png", "jpg", "webp"] {
        let f = archivo::Formato::de_nombre(f).unwrap();
        let limpio = archivo::codificar(&img, f).unwrap();
        let mut p = archivo::PedidoArchivo::nuevo(TokenComprador("7".into()));
        p.metadatos = true;
        let marcado = archivo::marcar(&limpio, &p, &llave(), &Limites::default());
        for b in [Some(limpio), marcado.ok().map(|m| m.bytes)]
            .into_iter()
            .flatten()
        {
            let mut r = Rng::con_semilla(b.len() as u64);
            for i in 0..b.len().min(120) {
                v.push(b[..i].to_vec());
                let mut d = b.clone();
                d[i] = 0xff;
                v.push(d);
            }
            for _ in 0..300 {
                let mut d = b.clone();
                for _ in 0..1 + r.siguiente() % 4 {
                    let i = r.siguiente() as usize % d.len();
                    d[i] = r.siguiente() as u8;
                }
                v.push(d);
            }
            v.push(b[..b.len() - 1].to_vec());
            v.push(b);
        }
    }
    v
}

#[test]
fn archivos_rotos_y_limites() {
    let mut c = Casos::default();
    let mut sin_limite = Limites::default();
    sin_limite.bytes = u64::MAX;
    sin_limite.lado = u32::MAX;
    sin_limite.pixeles = u64::MAX;
    sin_limite.cuadros = u64::MAX;
    let mut cero = Limites::default();
    cero.bytes = 0;
    cero.lado = 0;
    cero.pixeles = 0;
    cero.cuadros = 0;
    for n in [0, 1, u64::MAX] {
        c.probar(format!("comprobar_bytes {n}"), || cero.comprobar_bytes(n));
    }
    let pedido = archivo::PedidoArchivo::nuevo(TokenComprador("7".into()));
    for (i, b) in archivos().iter().enumerate() {
        let n = b.len();
        c.probar(format!("de_bytes {i} ({n})"), || {
            archivo::Formato::de_bytes(b)
        });
        c.probar(format!("metadatos::leer {i} ({n})"), || {
            metadatos::leer(b).map(|m| {
                let _ = m.referencia_hex();
                archivo::comprador_de(&m, &C, &llave())
            })
        });
        c.probar(format!("comprobar_cabecera {i} ({n})"), || {
            traze_core::entrada::comprobar_cabecera(b, &Limites::default())
        });
        if i % 7 == 0 {
            c.probar(format!("comprobar_cabecera sin límite {i}"), || {
                traze_core::entrada::comprobar_cabecera(b, &sin_limite)
            });
            c.probar(format!("archivo::marcar {i} ({n})"), || {
                archivo::marcar(b, &pedido, &llave(), &Limites::default())
            });
            c.probar(format!("archivo::marcar con límite cero {i}"), || {
                archivo::marcar(b, &pedido, &llave(), &cero)
            });
            c.probar(format!("archivo::detectar {i} ({n})"), || {
                let contenidos = [C];
                archivo::detectar(
                    b,
                    archivo::Referencia::Contenidos(&contenidos),
                    &[],
                    &Limites::default(),
                )
            });
        }
    }
    c.verificar();
}

#[test]
fn imagenes_marcar_y_detectar() {
    let mut c = Casos::default();
    let ks = [llave()];
    for img in imagenes() {
        let d = format!("{:?}", img.dimensions());
        let din = image::DynamicImage::ImageRgb8(img.clone());
        for id in [0, 1023, 1024, u16::MAX] {
            c.probar(format!("marcar_rgb {d} {id}"), || {
                capas::marcar_rgb(&img, id, &llave(), &C)
            });
            for v in [VersionAlgoritmo::V1, VersionAlgoritmo::V3] {
                c.probar(format!("marcar_con_version {d} {id} {v:?}"), || {
                    capas::marcar_con_version(&img, id, &llave(), &C, v)
                });
            }
        }
        for f in ["png", "jpg", "webp"] {
            c.probar(format!("codificar {d} {f}"), || {
                archivo::codificar(&din, archivo::Formato::de_nombre(f)?)
            });
        }
        c.probar(format!("solo_plantilla {d}"), || {
            capas::solo_plantilla(&img, &llave())
        });
        for t in ["", "a", "ñandú 🙂", &"W".repeat(64), &"W".repeat(100_000)] {
            let mut p = capas::PedidoMarca::nuevo(TokenComprador("7".into()), C);
            p.texto_visible = Some(t.to_string());
            c.probar(format!("marcar_imagen {d} texto de {}", t.len()), || {
                capas::marcar_imagen(&din, &p, &llave())
            });
            for pos in [
                visible::Posicion::Abajo,
                visible::Posicion::Centro,
                visible::Posicion::Arriba,
            ] {
                c.probar(format!("escribir {d} {pos:?} {}", t.len()), || {
                    visible::escribir(&mut img.clone(), t, pos)
                });
            }
        }
        c.probar(format!("detectar_ciego_rgb {d}"), || {
            let r = imagen::detectar_ciego_rgb(&img, &[C], &ks);
            let _ = respuesta::json(&r, respuesta::Detalle::Completo);
            imagen::geometria_completa(&img, &r, &llave())
        });
        c.probar(format!("detectar_ciego_rgb {d} sin llaves"), || {
            imagen::detectar_ciego_rgb(&img, &[C], &[])
        });
        c.probar(format!("detectar_ciego_rgb {d} sin contenidos"), || {
            imagen::detectar_ciego_rgb(&img, &[], &ks)
        });
        c.probar(format!("suaves_ciegos_sin_busqueda {d}"), || {
            imagen::suaves_ciegos_sin_busqueda(&img, &C, &llave())
        });
        for k in [f64::NAN, 0.0, 1.0, 1e300] {
            c.probar(format!("detectar_ciego_forzado {d} {k}"), || {
                let g = [Proyectiva { m: [k; 9] }, Proyectiva::IDENTIDAD];
                imagen::detectar_ciego_forzado(&img, &[C], &llave(), &g)
            });
        }
        for orig in imagenes().into_iter().step_by(3) {
            let o = format!("{:?}", orig.dimensions());
            c.probar(format!("detectar_informado_rgb {d} con {o}"), || {
                imagen::detectar_informado_rgb(&img, &orig, &C, &ks)
            });
            c.probar(format!("suaves_sin_busqueda {d} con {o}"), || {
                imagen::suaves_sin_busqueda(&img, &orig, &C, &llave())
            });
            for (dx, lado) in [(0, 0), (0, 16), (5, 64), (usize::MAX, 16), (0, usize::MAX)] {
                c.probar(format!("informado_forzado {d} {o} {dx} {lado}"), || {
                    let g = [Geometria {
                        dx,
                        dy: dx,
                        ancho: lado,
                        alto: lado,
                    }];
                    imagen::detectar_informado_forzado(&img, &orig, &C, &llave(), &g)
                });
            }
        }
        let oro = image::DynamicImage::new_rgb8(20, 20);
        for (o, modo) in [
            (None, Modo::Ciego),
            (None, Modo::Informado),
            (Some(&oro), Modo::Informado),
        ] {
            c.probar(format!("imagen::detectar {d} {modo:?}"), || {
                imagen::detectar(&din, o, modo, &[C], &ks)
            });
        }
    }
    c.verificar();
}

/// Un clip que declara una cantidad de cuadros y entrega planos con cualquier forma.
struct Raro {
    n: usize,
    planos: Vec<PlanoY>,
}

impl video::Clip for Raro {
    fn cuadros(&self) -> usize {
        self.n
    }

    fn luma(&mut self, i: usize) -> Resultado<PlanoY> {
        Ok(self.planos[i % self.planos.len()].clone())
    }
}

#[test]
fn video_clips_cuadros_y_y4m() {
    let mut c = Casos::default();
    let ks = [llave()];
    let entero = |w, h| Raro {
        n: 3,
        planos: vec![PlanoY::nuevo(w, h)],
    };
    for p in planos() {
        let d = format!("{}x{} con {}", p.ancho, p.alto, p.datos.len());
        for n in [0, 1, 3] {
            let raro = || Raro {
                n,
                planos: vec![p.clone()],
            };
            c.probar(format!("video ciego {d} {n}"), || {
                video::ciego::detectar(&mut raro(), &[C], &ks)
            });
            c.probar(format!("sumas_por_cuadro {d} {n}"), || {
                video::ciego::sumas_por_cuadro(&mut raro(), n)
            });
            c.probar(format!("video informado {d} {n}"), || {
                video::informado::detectar(&mut raro(), &mut entero(64, 64), &C, &ks)
            });
            c.probar(format!("video informado original {d} {n}"), || {
                video::informado::detectar(&mut entero(64, 64), &mut raro(), &C, &ks)
            });
        }
    }
    c.probar("sumas_por_cuadro enorme", || {
        video::ciego::sumas_por_cuadro(&mut entero(8, 8), usize::MAX)
    });

    let m = video::Marcador::nuevo(u16::MAX, &llave(), &C);
    let rango = video::y4m::Rango::Limitado;
    for (w, h, n) in [
        (0, 0, 0),
        (1, 1, 1),
        (8, 8, 64),
        (8, 8, 3),
        (64, 64, 5000),
        (usize::MAX, 2, 8),
        (2, usize::MAX, 8),
        (1 << 40, 1 << 40, 0),
    ] {
        let d = format!("{w}x{h} con {n}");
        c.probar(format!("marcar_y {d}"), || {
            // Un plano que no mide lo declarado no puede pasar por marcado.
            let r = m.marcar_y(&mut vec![100; n], w, h, rango);
            assert_eq!(r.is_ok(), w.checked_mul(h) == Some(n));
        });
        c.probar(format!("pesos_y {d}"), || {
            video::marcar::pesos_y(&mut vec![100; n], w, h, rango)
        });
        c.probar(format!("a_luma {d}"), || {
            video::y4m::a_luma(&vec![100; n], w, h, rango)
        });
    }
    for mut img in imagenes() {
        c.probar(
            format!("Marcador::marcar_rgb {:?}", img.dimensions()),
            || m.marcar_rgb(&mut img),
        );
    }

    let cab = video::y4m::Cabecera::nueva(16, 16, (25, 1), rango).unwrap();
    for w in ENORMES.into_iter().chain([0, 1, 100]) {
        c.probar(format!("Cabecera::nueva {w}"), || {
            video::y4m::Cabecera::nueva(w, w, (0, 0), rango)
        });
        // Dimensiones cambiadas después de crear la cabecera.
        let mut otra = cab.clone();
        otra.ancho = w;
        otra.alto = w;
        let mut q = video::y4m::Cuadro::nuevo(&cab);
        c.probar(format!("bytes_por_cuadro {w}"), || otra.bytes_por_cuadro());
        c.probar(format!("Cuadro::nuevo {w}"), || {
            video::y4m::Cuadro::nuevo(&otra).capacidad()
        });
        c.probar(format!("planos {w}"), || q.planos(&otra).0.len());
        c.probar(format!("y_mut {w}"), || q.y_mut(&otra).len());
        c.probar(format!("Escritor {w}"), || {
            let mut e = video::y4m::Escritor::nuevo(Vec::new(), &otra)?;
            e.escribir(&q)?;
            e.terminar()
        });
    }
    let mut clip = Vec::from(&b"YUV4MPEG2 W16 H16 F25:1\nFRAME\n"[..]);
    clip.extend(vec![90u8; 384]);
    for i in 0..clip.len() {
        c.probar(format!("Lector truncado en {i}"), || {
            let mut l = video::y4m::Lector::nuevo(Cursor::new(&clip[..i]), Limites::default())?;
            let mut q = video::y4m::Cuadro::default();
            let _ = l.cabecera();
            l.siguiente(&mut q)
        });
        c.probar(format!("Indexado truncado en {i}"), || {
            video::y4m::Indexado::nuevo(Cursor::new(&clip[..i]), Limites::default()).map(|mut x| {
                let _ = x.cabecera();
                video::Clip::luma(&mut x, usize::MAX)
            })
        });
    }
    for hilos in [0, 1, 2, 1 << 40, usize::MAX] {
        c.probar(format!("marcar_y4m con {hilos} hilos"), || {
            let mut l = video::y4m::Lector::nuevo(Cursor::new(&clip[..]), Limites::default())?;
            let mut s = video::y4m::Escritor::nuevo(Vec::new(), &cab)?;
            video::marcar::marcar_y4m(&mut l, &mut s, &m, hilos)
        });
    }

    let carpeta = std::env::temp_dir().join(format!("traze-panico-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    let abrir = |p: &Path| video::png::Secuencia::abrir(p, Limites::default());
    c.probar("Secuencia vacía", || abrir(&carpeta).map(|_| ()));
    std::fs::write(carpeta.join("0.png"), b"no es un png").unwrap();
    c.probar("Secuencia rota", || {
        abrir(&carpeta).map(|s| {
            let _ = (s.archivos().len(), s.contenido(), s.cuadro(0));
            s.cuadro(usize::MAX).map(|_| ())
        })
    });
    std::fs::remove_dir_all(&carpeta).unwrap();
    c.verificar();
}
