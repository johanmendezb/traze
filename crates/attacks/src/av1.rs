//! Recompresión con AV1, solo como ataque (DEC-005). rav1e codifica pero no decodifica: la copia son sus cuadros
//! reconstruidos.
//!
//! El campo `rec` de cada paquete es el mismo cuadro que el codificador usa como referencia de los siguientes, ya
//! con los tres filtros de bucle que lleva la norma (antibloques, direccional y de restauración). Sin grano de
//! película, que aquí queda apagado, eso es lo que ve quien reproduce el archivo.

use rav1e::prelude::*;
use traze_core::video::y4m::{Cabecera, Cuadro};

/// Clip recomprimido y lo que ocupa.
pub struct Recomprimido {
    pub cuadros: Vec<Cuadro>,
    /// Paquetes AV1, uno por cuadro mostrado.
    pub paquetes: Vec<Vec<u8>>,
}

/// Codifica en 4:2:0 de 8 bits con cuantizador constante (0 a 255; más alto es peor) y la velocidad más alta
/// del codificador. Los tres canales pasan por el códec.
pub fn recomprimir(cab: &Cabecera, cuadros: &[Cuadro], cuantizador: u8) -> Recomprimido {
    codificar(
        cab,
        cuadros,
        cuantizador,
        SpeedSettings::from_preset(VELOCIDAD),
    )
}

const VELOCIDAD: u8 = 10;

fn codificar(
    cab: &Cabecera,
    cuadros: &[Cuadro],
    cuantizador: u8,
    speed_settings: SpeedSettings,
) -> Recomprimido {
    let (w, h) = (cab.ancho, cab.alto);
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let config = Config::new().with_encoder_config(EncoderConfig {
        width: w,
        height: h,
        time_base: Rational::new(1, 30),
        chroma_sampling: ChromaSampling::Cs420,
        quantizer: cuantizador as usize,
        speed_settings,
        ..Default::default()
    });
    let mut ctx: Context<u8> = config.new_context().expect("configuración válida");
    let mut salida: Vec<Option<Cuadro>> = vec![None; cuadros.len()];
    let mut paquetes = Vec::with_capacity(cuadros.len());
    for c in cuadros {
        let mut f = ctx.new_frame();
        let (y, uv) = c.datos.split_at(w * h);
        let (u, v) = uv.split_at(cw * ch);
        for (p, (d, paso)) in f.planes.iter_mut().zip([(y, w), (u, cw), (v, cw)]) {
            p.copy_from_raw_u8(d, paso, 1);
        }
        ctx.send_frame(f).expect("hay cupo para el cuadro");
        recibir(&mut ctx, cab, &mut salida, &mut paquetes);
    }
    ctx.flush();
    recibir(&mut ctx, cab, &mut salida, &mut paquetes);
    Recomprimido {
        cuadros: (salida.into_iter())
            .map(|c| c.expect("un paquete por cuadro"))
            .collect(),
        paquetes,
    }
}

fn recibir(
    ctx: &mut Context<u8>,
    cab: &Cabecera,
    salida: &mut [Option<Cuadro>],
    paquetes: &mut Vec<Vec<u8>>,
) {
    let (w, h) = (cab.ancho, cab.alto);
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    loop {
        match ctx.receive_packet() {
            Ok(p) => {
                let rec = p.rec.expect("todo paquete muestra un cuadro");
                let mut c = Cuadro::nuevo(cab);
                let (y, uv) = c.datos.split_at_mut(w * h);
                let (u, v) = uv.split_at_mut(cw * ch);
                for (f, (d, paso, alto)) in
                    (rec.planes.iter()).zip([(y, w, h), (u, cw, ch), (v, cw, ch)])
                {
                    f.copy_to_raw_u8(&mut d[..paso * alto], paso, 1);
                }
                salida[p.input_frameno as usize] = Some(c);
                paquetes.push(p.data);
            }
            Err(EncoderStatus::Encoded) => {}
            Err(EncoderStatus::NeedMoreData | EncoderStatus::LimitReached) => return,
            Err(e) => panic!("rav1e: {e}"),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use traze_core::rng::Rng;
    use traze_synth::Video;

    fn clip(n: usize) -> (Cabecera, Vec<Cuadro>) {
        let v = Video::nuevo(162, 90, n, 1, &mut Rng::con_semilla(5));
        (v.cabecera().clone(), (0..n).map(|i| v.cuadro(i)).collect())
    }

    /// Error cuadrático medio por canal.
    fn errores(cab: &Cabecera, a: &[Cuadro], b: &[Cuadro]) -> [f64; 3] {
        let y = cab.ancho * cab.alto;
        let c = (cab.bytes_por_cuadro() - y) / 2;
        [(0, y), (y, c), (y + c, c)].map(|(i, n)| {
            let e = a.iter().zip(b).flat_map(|(a, b)| {
                (a.datos[i..i + n].iter().zip(&b.datos[i..i + n]))
                    .map(|(x, y)| (*x as f64 - *y as f64).powi(2))
            });
            e.sum::<f64>() / (n * a.len()) as f64
        })
    }

    #[test]
    fn pierde_en_los_tres_canales_y_mas_con_menos_calidad() {
        let (cab, v) = clip(12);
        let (a, b) = (recomprimir(&cab, &v, 100), recomprimir(&cab, &v, 200));
        assert_eq!((a.cuadros.len(), a.paquetes.len()), (12, 12));
        let (ea, eb) = (errores(&cab, &v, &a.cuadros), errores(&cab, &v, &b.cuadros));
        for k in 0..3 {
            assert!(ea[k] > 0.0 && ea[k] < eb[k], "{ea:?} {eb:?}");
        }
        assert!(eb[0] < 400.0, "{eb:?}");
        let bytes = |r: &Recomprimido| r.paquetes.iter().map(Vec::len).sum::<usize>();
        assert!(bytes(&b) < bytes(&a) && bytes(&a) < 12 * cab.bytes_por_cuadro() / 5);
        // Repetible.
        assert!(recomprimir(&cab, &v, 200).paquetes == b.paquetes);
    }

    /// Si `rec` saliera antes de los filtros de bucle, apagarlos no cambiaría un cuadro intra más que por las
    /// decisiones del codificador. `examples/av1_a_avif.rs` lo comprueba contra un decodificador ajeno.
    #[test]
    fn la_reconstruccion_lleva_los_filtros() {
        let (cab, v) = clip(1);
        let con = codificar(&cab, &v, 180, SpeedSettings::from_preset(VELOCIDAD));
        let mut s = SpeedSettings::from_preset(VELOCIDAD);
        s.cdef = false;
        s.lrf = false;
        let sin = codificar(&cab, &v, 180, s);
        assert!(con.cuadros != sin.cuadros);
    }
}
