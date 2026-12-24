//! Mezclas de copias de varios compradores, de punta a punta sobre escenas sintéticas.

use traze_core::{
    capas,
    imagen::{detectar_ciego_rgb, detectar_informado_rgb},
    rng::Rng,
    IdContenido, LlaveCliente, VersionAlgoritmo,
};
use traze_synth::Escena;

fn copias(
    o: &image::RgbImage,
    ids: &[u16],
    k: &LlaveCliente,
    c: &IdContenido,
) -> Vec<image::RgbImage> {
    ids.iter().map(|i| capas::marcar_rgb(o, *i, k, c)).collect()
}

fn promedio(v: &[image::RgbImage]) -> image::RgbImage {
    let n = v.len() as u32;
    image::RgbImage::from_fn(v[0].width(), v[0].height(), |x, y| {
        let s = |q: usize| v.iter().map(|i| i.get_pixel(x, y)[q] as u32).sum::<u32>();
        image::Rgb([0, 1, 2].map(|q| ((s(q) + n / 2) / n) as u8))
    })
}

fn franjas(v: &[image::RgbImage]) -> image::RgbImage {
    let (w, h) = v[0].dimensions();
    let n = v.len() as u32;
    image::RgbImage::from_fn(w, h, |x, y| *v[(y * n / h) as usize].get_pixel(x, y))
}

#[test]
fn mezclas_de_dos_y_tres_en_todas_las_escenas() {
    for (i, e) in Escena::TODAS.iter().enumerate() {
        let mut r = Rng::con_semilla(700 + i as u64);
        let o = traze_synth::imagen(*e, 256, 256, &mut r);
        let k = [LlaveCliente::desde_bytes([40 + i as u8; 32])];
        let c = IdContenido::de_bytes(o.as_raw());
        for ids in [&[3u16, 640][..], &[3, 640, 999]] {
            let v = copias(&o, ids, &k[0], &c);
            for (que, m) in [("promedio", promedio(&v)), ("franjas", franjas(&v))] {
                for d in [
                    detectar_ciego_rgb(&m, &[c], &k),
                    detectar_informado_rgb(&m, &o, &c, &k),
                ] {
                    let caso = format!("{} {que} {}", e.nombre(), ids.len());
                    assert!(!d.acusados.is_empty(), "{caso}: {:.1}", d.puntaje_maximo);
                    for a in &d.acusados {
                        let j: u16 = a.token.0.parse().unwrap();
                        assert!(ids.contains(&j), "{caso}: acusó a {j}");
                        assert_eq!(a.version, VersionAlgoritmo::ACTUAL);
                        assert!(a.prob_falsa <= 1e-3);
                    }
                }
            }
        }
    }
}

/// Defecto del formato 2: tres copias promediadas y luego recortadas a las posiciones donde coinciden
/// (lo que hace JPEG) también se parecen a un cuarto comprador. Se simula en el código corrector y no se
/// acusa a nadie. La palabra de Tardos no tiene ese problema.
#[test]
fn tres_copias_del_formato_anterior_no_acusan_a_un_inocente() {
    use traze_core::{acusar::Codigo, ecc};
    let coincidir = |v: [Vec<i8>; 3]| -> Vec<f32> {
        (0..v[0].len())
            .map(|i| {
                let s: i8 = v.iter().map(|p| p[i]).sum();
                (s / 3) as f32
            })
            .collect()
    };
    let p = ecc::puntajes(&coincidir([3, 40, 700].map(ecc::codificar_valor))).unwrap();
    let inocente = p[3 ^ 40 ^ 700];
    assert!(inocente > ecc::umbral(1), "el defecto existe: {inocente}");
    assert!(ecc::mezcla_ambigua(&p));
    // Con dos copias no hay ambigüedad.
    let (a, b) = (ecc::codificar_valor(3), ecc::codificar_valor(40));
    let z: Vec<f32> = a.iter().zip(&b).map(|(x, y)| (x + y) as f32).collect();
    assert!(!ecc::mezcla_ambigua(&ecc::puntajes(&z).unwrap()));

    let (k, c) = (LlaveCliente::desde_bytes([8; 32]), IdContenido([8; 32]));
    let palabra = |j| traze_core::acusar::palabra(&k, &c, j);
    let z = coincidir([palabra(3), palabra(40), palabra(700)]);
    let p = Codigo::de_llave(&k, &c).puntajes(&z).unwrap();
    for (j, u) in p.iter().enumerate() {
        assert_eq!(*u > ecc::umbral(1), [3, 40, 700].contains(&j), "{j}: {u}");
    }
}

/// Lo mismo de punta a punta, con JPEG de verdad.
#[test]
fn mezcla_de_copias_v2_con_jpeg() {
    let mut ambiguas = 0;
    for s in 0..12u64 {
        let mut r = Rng::con_semilla(740 + s);
        let o = traze_synth::imagen(Escena::TODAS[s as usize % 6], 256, 256, &mut r);
        let k = LlaveCliente::desde_bytes([60 + s as u8; 32]);
        let c = IdContenido::de_bytes(o.as_raw());
        let ids = [11u16, 222, 877];
        let v = ids.map(|j| capas::marcar_con_version(&o, j, &k, &c, VersionAlgoritmo::V2));
        let mut b = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 75)
            .encode_image(&promedio(&v))
            .unwrap();
        let m = image::load_from_memory(&b).unwrap().to_rgb8();
        let k = std::slice::from_ref(&k);
        for d in [
            detectar_ciego_rgb(&m, &[c], k),
            detectar_informado_rgb(&m, &o, &c, k),
        ] {
            ambiguas += d.mezcla_ambigua as usize;
            assert!(d.acusados.is_empty() || !d.mezcla_ambigua);
            for a in &d.acusados {
                assert!(ids.contains(&a.token.0.parse().unwrap()), "{s}");
            }
        }
    }
    assert!(ambiguas > 0);
}

/// Con otra llave u otro contenido, la mezcla no acusa a nadie.
#[test]
fn mezcla_con_datos_equivocados_no_acusa() {
    let o = traze_synth::imagen(Escena::Mezcla, 256, 256, &mut Rng::con_semilla(720));
    let (k, otra) = (
        LlaveCliente::desde_bytes([1; 32]),
        LlaveCliente::desde_bytes([2; 32]),
    );
    let (c, otro) = (IdContenido([1; 32]), IdContenido([2; 32]));
    let m = promedio(&copias(&o, &[1, 2, 3], &k, &c));
    for (k, c) in [(&otra, &c), (&k, &otro)] {
        let k = std::slice::from_ref(k);
        assert!(detectar_ciego_rgb(&m, &[*c], k).acusados.is_empty());
        assert!(detectar_informado_rgb(&m, &o, c, k).acusados.is_empty());
    }
}

/// Más contenidos que los que caben en una tanda: el verdadero va en la segunda.
#[test]
fn contenidos_por_tandas() {
    let o = traze_synth::imagen(Escena::Figuras, 256, 256, &mut Rng::con_semilla(730));
    let k = LlaveCliente::desde_bytes([3; 32]);
    let id = |i: u32| IdContenido::de_bytes(&i.to_le_bytes());
    let ids: Vec<IdContenido> = (0..150).map(id).collect();
    let m = capas::marcar_rgb(&o, 44, &k, &ids[140]);
    let d = detectar_ciego_rgb(&m, &ids, std::slice::from_ref(&k));
    assert_eq!(d.acusados.len(), 1);
    assert_eq!(d.acusados[0].token.0, "44");
    assert_eq!(d.acusados[0].contenido, ids[140]);
}
