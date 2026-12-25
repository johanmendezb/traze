//! Comprueba que el cuadro reconstruido de rav1e es el que ve quien reproduce el archivo.
//!
//! Escribe un cuadro intra en gris como AVIF y su reconstrucción como PNG. Un visor ajeno al repositorio decodifica
//! el AVIF y los dos tienen que ser iguales píxel a píxel. Con crominancia neutra y rango completo, el gris
//! decodificado es el plano Y sin conversión de por medio. Uso: `-- carpeta [cuantizador]`.

use traze_attacks::av1::recomprimir;
use traze_core::{
    rng::Rng,
    video::y4m::{Cabecera, Cuadro, Rango},
};

fn caja(tipo: &str, partes: &[&[u8]]) -> Vec<u8> {
    let n: usize = 8 + partes.iter().map(|p| p.len()).sum::<usize>();
    let mut v = (n as u32).to_be_bytes().to_vec();
    v.extend(tipo.as_bytes());
    partes.iter().for_each(|p| v.extend(*p));
    v
}

/// Contenedor mínimo de una imagen AV1 (AVIF, sobre ISO/IEC 23008-12).
fn avif(obus: &[u8], w: u32, h: u32) -> Vec<u8> {
    let ftyp = caja("ftyp", &[b"avif\0\0\0\0avifmif1miaf"]);
    let hdlr = caja("hdlr", &[&[0; 8], b"pict", &[0; 13]]);
    let pitm = caja("pitm", &[&[0, 0, 0, 0, 0, 1]]);
    let infe = caja("infe", &[&[2, 0, 0, 0, 0, 1, 0, 0], b"av01\0"]);
    let iinf = caja("iinf", &[&[0, 0, 0, 0, 0, 1], &infe]);
    let ispe = caja("ispe", &[&[0; 4], &w.to_be_bytes(), &h.to_be_bytes()]);
    let pixi = caja("pixi", &[&[0, 0, 0, 0, 3, 8, 8, 8]]);
    // Perfil 0, nivel 2.0, 8 bits, 4:2:0.
    let av1c = caja("av1C", &[&[0x81, 0x00, 0x0c, 0x00]]);
    let colr = caja("colr", &[b"nclx", &[0, 1, 0, 13, 0, 6, 0x80]]);
    let ipco = caja("ipco", &[&ispe, &pixi, &av1c, &colr]);
    let ipma = caja("ipma", &[&[0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 4, 1, 2, 0x83, 4]]);
    let iprp = caja("iprp", &[&ipco, &ipma]);
    let meta = |inicio: u32| {
        let iloc = caja(
            "iloc",
            &[
                &[0, 0, 0, 0, 0x44, 0, 0, 1, 0, 1, 0, 0, 0, 1],
                &inicio.to_be_bytes(),
                &(obus.len() as u32).to_be_bytes(),
            ],
        );
        caja("meta", &[&[0; 4], &hdlr, &pitm, &iloc, &iinf, &iprp])
    };
    let inicio = (ftyp.len() + meta(0).len() + 8) as u32;
    [ftyp, meta(inicio), caja("mdat", &[obus])].concat()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let carpeta = std::path::Path::new(a.first().expect("falta la carpeta"));
    let q = a.get(1).and_then(|q| q.parse().ok()).unwrap_or(180);
    let (w, h) = (480u32, 272u32);
    let cab = Cabecera::nueva(w as usize, h as usize, (30, 1), Rango::Completo).unwrap();
    let e = traze_synth::Escena::Mezcla;
    let img = image::DynamicImage::from(traze_synth::imagen(e, w, h, &mut Rng::con_semilla(5)));
    let n = (w * h) as usize;
    let mut c = Cuadro::nuevo(&cab);
    c.datos.fill(128);
    c.datos[..n].copy_from_slice(img.to_luma8().as_raw());
    let r = recomprimir(&cab, &[c], q);
    let y = r.cuadros[0].datos[..n].to_vec();
    let obus = &r.paquetes[0];
    std::fs::write(carpeta.join("cuadro.avif"), avif(obus, w, h)).unwrap();
    let img = image::GrayImage::from_raw(w, h, y).unwrap();
    img.save(carpeta.join("reconstruido.png")).unwrap();
    println!("{} bytes de AV1", obus.len());
}
