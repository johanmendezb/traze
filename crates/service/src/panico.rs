//! Un cálculo que entra en pánico no deja salir detalles ni se queda con el turno. Solo existe en las pruebas
//! de la librería: el binario no lleva el punto de inyección.

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

use super::{arrancar_en_hilo, clientes::Clientes, config::Config, registro::Registro};

#[path = "../tests/comun/mod.rs"]
mod comun;

use comun::*;

static ENCENDIDO: AtomicBool = AtomicBool::new(false);
const DETALLE: &str = "detalle interno que no debe salir";

pub(super) fn inyectar() {
    if ENCENDIDO.load(SeqCst) {
        panic!("{DETALLE}");
    }
}

#[test]
fn un_panico_responde_500_y_libera_el_turno() {
    let k = [llave(1, 1)];
    let texto = archivo_de_clientes(&[("a", &k)]);
    let mut cfg = Config::con_clientes(Clientes::de_texto(&texto).unwrap());
    // Un solo turno y un solo lugar: si algo no se libera, la petición siguiente no pasa.
    cfg.concurrencia = 1;
    cfg.admitidas = 1;
    cfg.por_cliente = 1;
    let (registro, lineas) = Registro::capturado();
    let d = arrancar_en_hilo(cfg, registro);
    let img = imagen(1, 64, 64);
    let embed: [(&str, &[u8]); 2] = [("archivo", &img), ("token", b"5")];
    let detect: [(&str, &[u8]); 2] = [("sospechosa", &img), ("original", &img)];

    ENCENDIDO.store(true, SeqCst);
    for _ in 0..3 {
        for (ruta, campos) in [("/v1/embed", &embed), ("/v1/detect", &detect)] {
            let r = enviar(d, ruta, "a", campos);
            assert_eq!((r.codigo, r.error().as_str()), (500, "error_interno"));
            let todo = format!("{:?}{}", r.cabeceras, r.texto());
            assert!(!todo.contains(DETALLE) && !todo.contains("panic"), "{todo}");
        }
    }
    ENCENDIDO.store(false, SeqCst);
    assert_eq!(enviar(d, "/v1/embed", "a", &embed).codigo, 200);
    assert_eq!(enviar(d, "/v1/detect", "a", &detect).codigo, 200);
    let m = obtener(d, "/metricas", Some("operador")).texto();
    assert!(m.contains("traze_calculos_activos 0"), "{m}");
    assert!(!format!("{:?}", lineas.lock()).contains(DETALLE));
}
