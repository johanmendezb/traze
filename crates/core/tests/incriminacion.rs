//! Una coalición de dos no puede acusar a un inocente con los formatos retirados (DEC-029, E11-T002).
//!
//! No reproduce el ataque: escribe con la llave, que la coalición no tiene, el mejor resultado al que podría
//! llegar. Si ni esa copia acusa, ninguna peor lo hace.

use traze_core::{
    color, ecc,
    espectro::{self, Correlador, Ensanchado},
    imagen::{detectar_ciego_rgb, detectar_informado_rgb, umbral_ciego},
    rng::Rng,
    video::{ciego, informado, Clip},
    IdContenido, LlaveCliente, PlanoY, Resultado, VersionAlgoritmo,
};
use traze_synth::Escena;

struct Quieto(PlanoY);

impl Clip for Quieto {
    fn cuadros(&self) -> usize {
        12
    }
    fn luma(&mut self, _: usize) -> Resultado<PlanoY> {
        Ok(self.0.clone())
    }
}

#[test]
fn dos_compradores_no_incriminan_con_los_formatos_retirados() {
    for (s, v) in (0..4).flat_map(|s| [VersionAlgoritmo::V1, VersionAlgoritmo::V2].map(|v| (s, v)))
    {
        let mut r = Rng::con_semilla(900 + s);
        let o = traze_synth::imagen(Escena::TODAS[s as usize % 6], 256, 256, &mut r);
        let k = LlaveCliente::desde_bytes([90 + s as u8; 32]);
        let c = IdContenido::de_bytes(o.as_raw());
        let [a, b, inocente] = [17u16, 640, 333].map(ecc::codificar_valor);
        // Donde las dos copias coinciden no saben qué hay; donde difieren escriben lo que tendría el inocente.
        let bits: Vec<i8> = (a.iter().zip(&b).zip(&inocente))
            .map(|((a, b), i)| if a == b { *a } else { *i })
            .collect();
        let y = color::luminancia(&o);
        let ens = || Ensanchado::de_llave(v, &k, &c);
        let copia = color::sumar_a_luminancia(&o, &espectro::senal(&y, &bits, &ens(), 1.0));

        // La señal está: con el código viejo, el inocente pasaba el umbral de hoy.
        let mut residuo = color::luminancia(&copia);
        (residuo.datos.iter_mut().zip(&y.datos)).for_each(|(m, o)| *m -= o);
        let pesos = espectro::pesos_bloque(&y, v.perfil(), 1.0);
        let z = Correlador::nuevo(ens()).suaves(&residuo, 0, 0, &pesos, 256);
        assert!(ecc::puntajes(&z).unwrap()[333] > umbral_ciego(1, 1));

        let k = std::slice::from_ref(&k);
        let (mut m, mut q) = (Quieto(color::luminancia(&copia)), Quieto(y));
        for d in [
            detectar_ciego_rgb(&copia, &[c], k),
            detectar_informado_rgb(&copia, &o, &c, k),
            ciego::detectar(&mut m, &[c], k).unwrap(),
            informado::detectar(&mut m, &mut q, &c, k).unwrap().0,
        ] {
            assert!(d.acusados.is_empty(), "{v:?} {s}: {:?}", d.acusados);
        }
    }
}
