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
                        assert_eq!(a.version, VersionAlgoritmo::V3);
                        assert!(a.prob_falsa <= 1e-3);
                    }
                }
            }
        }
    }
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
