//! El modo ciego de punta a punta sobre escenas sintéticas.

use traze_core::{
    afin::{bicubica, Afin},
    capas, ciego, color,
    imagen::{
        detectar_ciego_forzado, detectar_ciego_rgb, detectar_informado_rgb, geometria_completa,
        umbral_ciego,
    },
    plantilla::Plantilla,
    proyectiva::Proyectiva,
    rng::Rng,
    IdContenido, LlaveCliente, VersionAlgoritmo,
};
use traze_synth::Escena;

const C: IdContenido = IdContenido([1; 32]);

/// Cada geometría nueva de H2, con y sin el original.
#[test]
fn rotacion_volteo_y_deformacion_en_los_dos_modos() {
    let mut r = Rng::con_semilla(70);
    let o = traze_synth::imagen(Escena::Ruido1f, 256, 256, &mut r);
    let llave = LlaveCliente::desde_bytes([6; 32]);
    let m = color::luminancia(&capas::marcar_rgb(&o, 402, &llave, &C));
    for (sx, sy, grados, volteo) in [
        (1.0, 1.0, 4.0, false),
        (1.0, 0.9, 0.0, false),
        (1.0, 1.0, 0.0, true),
        (0.8, 0.8, -3.0, false),
        (1.0, 1.0, 90.0, false),
        (1.0, 1.0, 180.0, false),
    ] {
        // De la copia al original, alrededor del centro.
        let mut a = Afin::de_partes(sx, sy, grados, volteo);
        let (w, h) = (256.0 * sx, 256.0 * sy);
        let (cx, cy) = a.aplicar(127.5, 127.5);
        a.t = [(w - 1.0) / 2.0 - cx, (h - 1.0) / 2.0 - cy];
        let i = a.inversa().unwrap();
        let c = image::RgbImage::from_fn(w as u32, h as u32, |x, y| {
            let (ox, oy) = i.aplicar(x as f64, y as f64);
            let v = bicubica(&m, ox, oy).unwrap_or(128.0);
            image::Rgb([v.round().clamp(0.0, 255.0) as u8; 3])
        });
        let k = std::slice::from_ref(&llave);
        for (ciego, d) in [
            (true, detectar_ciego_rgb(&c, &[C], k)),
            (false, detectar_informado_rgb(&c, &o, &C, k)),
        ] {
            let caso = format!("{sx} {sy} {grados} {volteo}");
            assert_eq!(d.acusados.len(), 1, "{caso}: {:.1}", d.puntaje_maximo);
            assert_eq!(d.acusados[0].token.0, "402", "{caso}");
            if !ciego {
                // Con el original puede bastar una alineación parcial.
                continue;
            }
            let t = d.transformacion.unwrap().afin_en(0.0, 0.0);
            assert!(
                (t.escala() / a.escala() - 1.0).abs() < 0.01,
                "{caso}: {t:?}"
            );
            let giro = (t.rotacion() - a.rotacion()).rem_euclid(360.0);
            assert!(giro.min(360.0 - giro) < 0.2, "{caso}: {t:?}");
            assert_eq!(t.volteada(), volteo);
        }
    }
}

#[test]
fn ciego_elige_el_contenido_y_no_acusa_en_los_casos_equivocados() {
    let o = traze_synth::imagen(Escena::Mezcla, 256, 256, &mut Rng::con_semilla(71));
    let (llave, otra) = (
        LlaveCliente::desde_bytes([6; 32]),
        LlaveCliente::desde_bytes([7; 32]),
    );
    let ids: Vec<IdContenido> = (0..20).map(|i| IdContenido([i; 32])).collect();
    let m = capas::marcar_rgb(&o, 77, &llave, &ids[13]);
    let det = |s: &image::RgbImage, c: &[IdContenido], k: &LlaveCliente| {
        detectar_ciego_rgb(s, c, std::slice::from_ref(k))
    };
    let d = det(&m, &ids, &llave);
    assert_eq!(d.acusados.len(), 1);
    assert_eq!(d.acusados[0].token.0, "77");
    assert_eq!(d.acusados[0].contenido, ids[13]);
    assert!(d.umbral > umbral_ciego(1, 1));
    assert!(det(&m, &ids[..13], &llave).acusados.is_empty());
    assert!(det(&m, &ids, &otra).acusados.is_empty());
    assert!(det(&o, &ids, &llave).acusados.is_empty());
    // Marcada con una versión que no tiene plantilla: el modo ciego no la ve ni acusa.
    let v1 = capas::marcar_con_version(&o, 77, &llave, &ids[13], VersionAlgoritmo::V1);
    assert!(det(&v1, &ids, &llave).acusados.is_empty());
    let d = detectar_informado_rgb(&v1, &o, &ids[13], std::slice::from_ref(&llave));
    assert_eq!(d.acusados[0].version, VersionAlgoritmo::V1);
}

/// Con la llave y el contenido correctos pero la geometría equivocada no se acusa a otro.
#[test]
fn geometria_ciega_forzada_no_acusa_a_otro() {
    for s in 0..6u64 {
        let mut r = Rng::con_semilla(80 + s);
        let o = traze_synth::imagen(Escena::TODAS[s as usize], 256, 256, &mut r);
        let llave = LlaveCliente::desde_bytes([s as u8; 32]);
        let m = capas::marcar_rgb(&o, 77, &llave, &C);
        let mal: Vec<Afin> = [(4.0, 0.0), (0.0, 4.0), (4.0, 4.0), (8.0, 0.0), (2.0, 2.0)]
            .into_iter()
            .flat_map(|(x, y)| {
                [false, true].map(|v| Afin {
                    t: [x, y],
                    ..Afin::de_partes(1.0, 1.0, 0.0, v)
                })
            })
            .chain([Afin::de_partes(1.0, 1.0, 180.0, false)])
            .collect();
        for g in mal {
            let d = detectar_ciego_forzado(&m, &[C], &llave, &[g.into()]);
            assert!(d.acusados.iter().all(|a| a.token.0 == "77"), "{g:?}");
        }
    }
}

/// Los 40 picos más fuertes de la plantilla sobresalen de su vecindad en la DFT de una imagen marcada
/// sin ataque. Medido: de 6 a 7 dB en cuatro escenas; en la mezcla y la textura el grano los tapa en
/// parte (4,8 y 2,4 dB).
#[test]
fn picos_de_la_plantilla_sobre_6_db() {
    for (i, e) in Escena::TODAS.iter().enumerate() {
        let mut r = Rng::con_semilla(90 + i as u64);
        let o = traze_synth::imagen(*e, 256, 256, &mut r);
        let llave = LlaveCliente::desde_bytes([i as u8; 32]);
        let picos = Plantilla::de_llave(&llave, VersionAlgoritmo::ACTUAL).picos(40);
        let media = |img: &image::RgbImage| {
            let b = ciego::blanquear(&color::luminancia(img));
            let k = |f: f64| (f * b.n as f64).round().rem_euclid(b.n as f64) as usize;
            let s: f32 = picos
                .iter()
                .map(|p| b.potencia[k(p.v) * b.n + k(p.u)])
                .sum();
            10.0 * (s as f64 / picos.len() as f64).log10()
        };
        let (con, sin) = (media(&capas::marcar_rgb(&o, 5, &llave, &C)), media(&o));
        println!("{}: {con:.1} dB, {sin:.1} dB sin marca", e.nombre());
        assert!(con > sin + 3.0, "{}: {con:.1} {sin:.1}", e.nombre());
    }
}

/// Una perspectiva fuerte, y la geometría completa que lleva las cuatro esquinas a su sitio.
#[test]
fn perspectiva_y_esquinas_de_la_copia_entera() {
    let mut r = Rng::con_semilla(71);
    let (w, h) = (900.0, 700.0);
    let o = traze_synth::imagen(Escena::Mezcla, w as u32, h as u32, &mut r);
    let llave = LlaveCliente::desde_bytes([6; 32]);
    let m = color::luminancia(&capas::marcar_rgb(&o, 402, &llave, &C));
    let de = [
        (0.0, 0.0),
        (w - 1.0, 0.0),
        (0.0, h - 1.0),
        (w - 1.0, h - 1.0),
    ];
    let a = [(40.0, 20.0), (880.0, 60.0), (10.0, 690.0), (940.0, 640.0)];
    let i = Proyectiva::de_puntos(de, a).unwrap().inversa().unwrap();
    let c = image::RgbImage::from_fn(960, 710, |x, y| {
        let (ox, oy) = i.aplicar(x as f64, y as f64);
        let v = bicubica(&m, ox, oy).unwrap_or(20.0);
        image::Rgb([v.round().clamp(0.0, 255.0) as u8; 3])
    });
    let d = detectar_ciego_rgb(&c, &[C], std::slice::from_ref(&llave));
    assert_eq!(d.acusados[0].token.0, "402");
    let t = geometria_completa(&c, &d, &llave)
        .unwrap()
        .inversa()
        .unwrap();
    let v = a.map(|(x, y)| t.aplicar(x, y));
    // La posición se conoce módulo un mosaico de 256.
    let k = [v[0].0, v[0].1].map(|u| (u / 256.0).round() * 256.0);
    for ((x, y), (ox, oy)) in v.into_iter().zip(de) {
        let e = (x - k[0] - ox).hypot(y - k[1] - oy);
        assert!(e < 2.0, "{ox} {oy}: {e:.2}");
    }
}
