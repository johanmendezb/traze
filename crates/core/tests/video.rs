//! Video de punta a punta en memoria: marcar en streaming y detectar en los dos modos.

use std::io::Cursor;
use traze_core::{
    entrada::Limites,
    imagen,
    rng::Rng,
    video::{
        ciego, informado,
        marcar::marcar_y4m,
        y4m::{Cabecera, Cuadro, Escritor, Indexado, Lector},
        Clip, Marcador,
    },
    Error, IdContenido, LlaveCliente, PlanoY, Resultado,
};
use traze_synth::Video;

const C: IdContenido = IdContenido([5; 32]);

fn llave() -> LlaveCliente {
    LlaveCliente::desde_bytes([8; 32])
}

fn y4m(v: &Video) -> Vec<u8> {
    let mut e = Escritor::nuevo(Vec::new(), v.cabecera()).unwrap();
    (0..v.cuadros()).for_each(|i| e.escribir(&v.cuadro(i)).unwrap());
    e.terminar().unwrap()
}

fn marcar(b: &[u8], id: u16, hilos: usize) -> Vec<u8> {
    let mut l = Lector::nuevo(Cursor::new(b), Limites::default()).unwrap();
    let mut e = Escritor::nuevo(Vec::new(), &l.cabecera().clone()).unwrap();
    let m = Marcador::nuevo(id, &llave(), &C);
    marcar_y4m(&mut l, &mut e, &m, hilos).unwrap();
    e.terminar().unwrap()
}

fn abrir(b: &[u8]) -> Indexado<Cursor<&[u8]>> {
    Indexado::nuevo(Cursor::new(b), Limites::default()).unwrap()
}

/// Vista de un clip con los cuadros elegidos.
struct Vista<'a>(Indexado<Cursor<&'a [u8]>>, Vec<usize>);

impl Clip for Vista<'_> {
    fn cuadros(&self) -> usize {
        self.1.len()
    }
    fn luma(&mut self, i: usize) -> Resultado<PlanoY> {
        self.0.luma(self.1[i])
    }
}

#[test]
fn salida_identica_con_uno_y_varios_hilos_y_color_intacto() {
    let v = Video::nuevo(161, 90, 37, 2, &mut Rng::con_semilla(2));
    let b = y4m(&v);
    let uno = marcar(&b, 9, 1);
    for hilos in [2, 3, 8, 15] {
        assert!(marcar(&b, 9, hilos) == uno, "{hilos}");
    }
    assert_eq!(uno.len(), b.len());
    let cab = v.cabecera();
    let mut l = Lector::nuevo(Cursor::new(&uno), Limites::default()).unwrap();
    let mut c = Cuadro::default();
    for i in 0..37 {
        assert!(l.siguiente(&mut c).unwrap());
        let o = v.cuadro(i);
        let ((y, u, w), (yo, uo, wo)) = (c.planos(cab), o.planos(cab));
        assert!(y != yo && u == uo && w == wo);
        assert!(y.iter().zip(yo).all(|(a, b)| a.abs_diff(*b) < 30));
    }
}

#[test]
fn detecta_en_los_dos_modos_y_no_acusa_en_los_casos_equivocados() {
    let v = Video::nuevo(320, 192, 90, 3, &mut Rng::con_semilla(4));
    let b = y4m(&v);
    let m = marcar(&b, 640, 4);
    let k = [llave()];
    let otra = [LlaveCliente::desde_bytes([9; 32])];
    let otro = IdContenido([6; 32]);
    let ciega = |b: &[u8], c, k: &[_]| ciego::detectar(&mut abrir(b), &[c], k).unwrap();
    let informada = |b: &[u8], o: &[u8], c, k: &[_]| {
        informado::detectar(&mut abrir(b), &mut abrir(o), &c, k).unwrap()
    };
    let d = ciega(&m, C, &k);
    assert_eq!(d.acusados.len(), 1);
    assert_eq!(d.acusados[0].token.0, "640");
    let (d, i) = informada(&m, &b, C, &k);
    assert_eq!(d.acusados.len(), 1);
    assert_eq!(d.acusados[0].token.0, "640");
    assert!(i.por_residuo && i.parejas.iter().all(|(a, b)| a == b));
    for d in [
        ciega(&b, C, &k),
        ciega(&m, C, &otra),
        ciega(&m, otro, &k),
        informada(&b, &b, C, &k).0,
        informada(&m, &b, C, &otra).0,
        informada(&m, &b, otro, &k).0,
    ] {
        assert!(d.acusados.is_empty(), "{:?}", d.acusados);
    }
    // La llave que marcó puede no ser la primera.
    let d = ciega(&m, C, &[otra[0].clone(), k[0].clone()]);
    assert_eq!(d.acusados[0].token.0, "640");
    assert!(d.umbral > ciego::umbral(1, 1));
}

/// Un solo cuadro exportado como imagen se detecta con el detector de imágenes.
#[test]
fn un_cuadro_suelto_es_una_imagen_marcada() {
    let v = Video::nuevo(320, 192, 8, 0, &mut Rng::con_semilla(7));
    let m = marcar(&y4m(&v), 12, 1);
    let p = abrir(&m).luma(5).unwrap();
    let g = image::RgbImage::from_fn(320, 192, |x, y| {
        let v = p.datos[(y * 320 + x) as usize];
        image::Rgb([v.round().clamp(0.0, 255.0) as u8; 3])
    });
    let d = imagen::detectar_ciego_rgb(&g, &[C], &[llave()]);
    assert_eq!(d.acusados[0].token.0, "12");
}

/// Con 30 % de cuadros perdidos, tomas en otro orden y cuadros repetidos, cada cuadro halla el suyo.
#[test]
fn sincronia_con_cuadros_perdidos_y_tomas_permutadas() {
    let (mut bien, mut total) = (0, 0);
    for s in 0..6 {
        let v = Video::nuevo(320, 192, 200, 3, &mut Rng::con_semilla(40 + s));
        let b = y4m(&v);
        let m = marcar(&b, 33, 4);
        let mut r = Rng::con_semilla(s);
        let t = v.inicios();
        let verdad: Vec<usize> = (t[2]..200)
            .chain(0..t[1])
            .chain(t[1]..t[2])
            .filter(|_| r.uniforme() > 0.3)
            .flat_map(|i| vec![i; 1 + (i % 9 == 0) as usize])
            .collect();
        let mut copia = Vista(abrir(&m), verdad.clone());
        let (d, i) = informado::detectar(&mut copia, &mut abrir(&b), &C, &[llave()]).unwrap();
        assert_eq!(d.acusados[0].token.0, "33");
        assert!(i.por_residuo);
        total += i.parejas.len();
        bien += (i.parejas.iter())
            .filter(|(a, b)| verdad[*a].abs_diff(*b) <= 1)
            .count();
    }
    assert!(bien as f64 > 0.98 * total as f64, "{bien} de {total}");
}

#[test]
fn clips_raros_no_entran_en_panico() {
    let k = [llave()];
    for (w, h, n) in [
        (1, 1, 1),
        (8, 8, 3),
        (33, 500, 2),
        (40, 40, 1),
        (64, 64, 70),
    ] {
        let v = Video::nuevo(w, h, n, 0, &mut Rng::con_semilla(1));
        let b = y4m(&v);
        let m = marcar(&b, 1, 2);
        ciego::detectar(&mut abrir(&m), &[C], &k).unwrap();
        let o = y4m(&Video::nuevo(64, 48, 5, 0, &mut Rng::con_semilla(2)));
        informado::detectar(&mut abrir(&m), &mut abrir(&o), &C, &k).unwrap();
        informado::detectar(&mut abrir(&o), &mut abrir(&m), &C, &k).unwrap();
    }
    let vacio = b"YUV4MPEG2 W64 H64\n";
    let d = ciego::detectar(&mut abrir(vacio), &[C], &k).unwrap();
    assert!(d.acusados.is_empty());
    assert!(ciego::detectar(&mut abrir(vacio), &[], &k).is_err());
    assert!(ciego::detectar(&mut abrir(vacio), &[C], &[]).is_err());
}

/// Una carpeta de PNG puede traer cuadros de distinto tamaño.
#[test]
fn cuadros_de_distinto_tamano_son_un_error() {
    struct Mixto;
    impl Clip for Mixto {
        fn cuadros(&self) -> usize {
            10
        }
        fn luma(&mut self, i: usize) -> Resultado<PlanoY> {
            Ok(PlanoY::nuevo(64 + 8 * (i % 2), 64))
        }
    }
    let r = ciego::detectar(&mut Mixto, &[C], &[llave()]);
    assert!(matches!(r, Err(Error::Dimensiones(_))), "{r:?}");
    let v = Video::nuevo(64, 64, 10, 0, &mut Rng::con_semilla(1));
    let b = y4m(&v);
    let r = informado::detectar(&mut abrir(&b), &mut Mixto, &C, &[llave()]);
    assert!(matches!(r, Err(Error::Dimensiones(_))), "{r:?}");
    let mut o = Mixto;
    let r = informado::detectar(&mut Mixto, &mut o, &C, &[llave()]);
    assert!(matches!(r, Err(Error::Dimensiones(_))), "{r:?}");
}

/// El margen crece con los cuadros sumados cuando un cuadro solo no basta.
#[test]
fn la_evidencia_crece_con_la_duracion() {
    use traze_core::acusar::Codigo;
    let v = Video::nuevo(160, 96, 60, 1, &mut Rng::con_semilla(11));
    let m = marcar(&y4m(&v), 5, 4);
    let sumas = ciego::sumas_por_cuadro(&mut abrir(&m), 40).unwrap();
    let ens = traze_core::espectro::Ensanchado::de_llave(
        traze_core::VersionAlgoritmo::ACTUAL,
        &llave(),
        &C,
    );
    let codigo = Codigo::de_llave(&llave(), &C);
    let puntaje = |n: usize| {
        let mut z = vec![0f32; traze_core::acusar::LONGITUD];
        for s in &sumas[..n] {
            z.iter_mut()
                .zip(s.suaves(&ens, 0, 0))
                .for_each(|(a, b)| *a += b);
        }
        codigo.puntajes(&z).unwrap()[5]
    };
    let (a, b, c) = (puntaje(1), puntaje(5), puntaje(40));
    assert!(a < b && b < c, "{a} {b} {c}");
}

#[test]
fn cabecera_nueva_se_lee_igual() {
    use traze_core::video::y4m::Rango;
    for r in [Rango::Limitado, Rango::Completo] {
        let c = Cabecera::nueva(33, 21, (24000, 1001), r).unwrap();
        let b = Escritor::nuevo(Vec::new(), &c).unwrap().terminar().unwrap();
        assert_eq!(abrir(&b).cabecera(), &c);
    }
}
