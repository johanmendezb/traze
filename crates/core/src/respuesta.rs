//! Respuesta de una detección en JSON, igual en la CLI y en el servicio.
//! Esquema en `docs/tecnico/esquema-deteccion.json`.

use crate::{
    json::{cadena, numero},
    Deteccion,
};

/// Cambia si un campo se quita o cambia de sentido.
pub(crate) const ESQUEMA: u32 = 1;

/// Cuánto se cuenta de una detección.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Detalle {
    /// Solo a quién se acusa. Con esto, repetir consultas no enseña cuánto falta para borrar la huella ni
    /// para fabricar la de otro (DEC-030).
    #[default]
    Reducido,
    /// Con puntajes y umbral. Solo para quien ya tiene la llave.
    Completo,
}

/// Una línea JSON, terminada en salto.
pub fn json(d: &Deteccion, detalle: Detalle) -> String {
    let compradores: Vec<String> = d.acusados.iter().map(|a| cadena(&a.token.0)).collect();
    let contenido = (d.acusados.first()).map_or("null".into(), |a| cadena(&a.contenido.a_hex()));
    let mut s = format!(
        "{{\"esquema\":{ESQUEMA},\"marca\":{},\"compradores\":[{}],\"contenido\":{contenido}",
        !d.acusados.is_empty(),
        compradores.join(",")
    );
    if detalle == Detalle::Completo {
        let acusados: Vec<String> = (d.acusados.iter())
            .map(|a| {
                format!(
                    "{{\"token\":{},\"puntaje_sigma\":{},\"prob_falsa\":{},\"id_llave\":{},\"version\":{}}}",
                    cadena(&a.token.0),
                    numero(a.puntaje_sigma),
                    numero(a.prob_falsa),
                    a.id_llave.0,
                    a.version.numero()
                )
            })
            .collect();
        s += &format!(
            ",\"puntaje_maximo\":{},\"umbral\":{},\"acusados\":[{}]",
            numero(d.puntaje_maximo),
            numero(d.umbral),
            acusados.join(",")
        );
    }
    s + "}\n"
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{
        carga::{IdLlave, VersionAlgoritmo},
        json::{leer, validar},
        Acusado, IdContenido, TokenComprador,
    };

    fn deteccion(tokens: &[&str]) -> Deteccion {
        Deteccion {
            acusados: (tokens.iter())
                .map(|t| Acusado {
                    token: TokenComprador(t.to_string()),
                    puntaje_sigma: 12.345,
                    prob_falsa: 1e-30,
                    version: VersionAlgoritmo::V4,
                    id_llave: IdLlave(3),
                    contenido: IdContenido([0xAB; 32]),
                })
                .collect(),
            puntaje_maximo: if tokens.is_empty() { f64::MIN } else { 12.345 },
            umbral: 6.78,
            alineacion: None,
            transformacion: None,
            foco: None,
            puntajes: Vec::new(),
        }
    }

    #[test]
    fn cumple_el_esquema_publicado() {
        let e = include_str!("../../../docs/tecnico/esquema-deteccion.json");
        let e = leer(e).unwrap();
        for t in [&[][..], &["731"], &["15", "907"]] {
            for detalle in [Detalle::Reducido, Detalle::Completo] {
                let j = json(&deteccion(t), detalle);
                validar(&leer(&j).unwrap(), &e).unwrap_or_else(|m| panic!("{m}: {j}"));
            }
        }
        for malo in [
            "{}",
            r#"{"esquema":2,"marca":false,"compradores":[],"contenido":null}"#,
            r#"{"esquema":1,"marca":false,"compradores":[],"contenido":null,"otro":1}"#,
            r#"{"esquema":1,"marca":false,"compradores":[7],"contenido":null}"#,
        ] {
            assert!(validar(&leer(malo).unwrap(), &e).is_err(), "{malo}");
        }
    }

    /// Dos detecciones que solo difieren en puntajes dan la misma respuesta reducida.
    #[test]
    fn lo_reducido_no_depende_del_puntaje() {
        for t in [&[][..], &["731"], &["15", "907"]] {
            let (a, mut b) = (deteccion(t), deteccion(t));
            b.puntaje_maximo += 1.0;
            b.umbral += 1.0;
            for x in &mut b.acusados {
                x.puntaje_sigma += 1.0;
                x.prob_falsa *= 2.0;
            }
            assert_eq!(json(&a, Detalle::Reducido), json(&b, Detalle::Reducido));
            assert_ne!(json(&a, Detalle::Completo), json(&b, Detalle::Completo));
        }
    }
}
