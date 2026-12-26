//! Configuración por variables de entorno. Todo límite tiene un valor por defecto y un tope: ninguno se
//! puede quitar (DEC-024).

use std::{net::SocketAddr, path::PathBuf, time::Duration};

use traze_core::{entrada::Limites, respuesta::Detalle};

use crate::clientes::Clientes;

/// Valor que hay que escribir para que la respuesta traiga puntajes. Es largo a propósito.
pub const ACEPTA_EL_RIESGO: &str = "acepto-el-riesgo";

pub struct Config {
    pub direccion: SocketAddr,
    pub clientes: Clientes,
    pub limites: Limites,
    /// Cálculos a la vez entre todos los clientes.
    pub concurrencia: usize,
    /// Peticiones dentro del servicio, contando las que suben su archivo o esperan turno.
    pub admitidas: usize,
    pub por_cliente: usize,
    /// Bytes de cuerpos en memoria entre todas las peticiones. Un cliente usa como mucho la mitad.
    pub memoria: u64,
    pub tiempo: Duration,
    /// Detecciones por cliente en cada ventana.
    pub cupo: usize,
    pub ventana: Duration,
    /// Contenidos candidatos en una detección sin el original.
    pub contenidos: usize,
    pub detalle: Detalle,
    /// Anota también los registros de nivel depuración.
    pub depuracion: bool,
}

impl Config {
    pub fn con_clientes(clientes: Clientes) -> Self {
        Self {
            direccion: SocketAddr::from(([127, 0, 0, 1], 8080)),
            clientes,
            limites: Limites::default(),
            concurrencia: std::thread::available_parallelism().map_or(1, |n| n.get()),
            admitidas: 50,
            por_cliente: 10,
            memoria: 1 << 30,
            tiempo: Duration::from_secs(60),
            cupo: 100,
            ventana: Duration::from_secs(24 * 3600),
            contenidos: 100,
            detalle: Detalle::Reducido,
            depuracion: false,
        }
    }

    /// Lee las variables `TRAZE_*` con la función dada.
    pub fn del_entorno(var: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let clientes = match var("TRAZE_CLIENTES") {
            Some(r) => Clientes::de_archivo(&PathBuf::from(r))?,
            None => Clientes::default(),
        };
        let mut c = Self::con_clientes(clientes);
        if let Some(d) = var("TRAZE_DIRECCION") {
            c.direccion = (d.parse())
                .map_err(|_| "TRAZE_DIRECCION debe ser una dirección como 127.0.0.1:8080")?;
        }
        let entero = |n: &str, defecto: u64, tope: u64| match var(n) {
            None => Ok(defecto.min(tope)),
            Some(t) => (t.parse::<u64>().ok())
                .filter(|v| (1..=tope).contains(v))
                .ok_or_else(|| format!("{n} debe ser un número entre 1 y {tope}")),
        };
        c.limites.bytes = entero("TRAZE_MAX_CUERPO_MB", c.limites.bytes >> 20, 2048)? << 20;
        c.limites.pixeles = entero("TRAZE_MAX_PIXELES", c.limites.pixeles, 400_000_000)?;
        c.limites.lado = entero("TRAZE_MAX_LADO", c.limites.lado as u64, 65_535)? as u32;
        c.concurrencia = entero("TRAZE_CONCURRENCIA", c.concurrencia as u64, 256)? as usize;
        c.admitidas = entero("TRAZE_ADMITIDAS", c.admitidas as u64, 10_000)? as usize;
        c.por_cliente = entero(
            "TRAZE_POR_CLIENTE",
            c.por_cliente as u64,
            c.admitidas as u64,
        )? as usize;
        c.memoria = entero("TRAZE_MEMORIA_ENTRADA_MB", c.memoria >> 20, 1 << 20)? << 20;
        c.tiempo = Duration::from_secs(entero("TRAZE_TIEMPO_S", c.tiempo.as_secs(), 3600)?);
        c.cupo = entero("TRAZE_CUPO_DETECCIONES", c.cupo as u64, 100_000)? as usize;
        c.ventana = Duration::from_secs(entero(
            "TRAZE_CUPO_VENTANA_S",
            c.ventana.as_secs(),
            31 * 86_400,
        )?);
        c.contenidos = entero("TRAZE_MAX_CONTENIDOS", c.contenidos as u64, 10_000)? as usize;
        c.detalle = match var("TRAZE_MOSTRAR_PUNTAJE").as_deref() {
            None | Some("") | Some("no") => Detalle::Reducido,
            Some(ACEPTA_EL_RIESGO) => Detalle::Completo,
            Some(_) => {
                return Err(format!(
                    "TRAZE_MOSTRAR_PUNTAJE solo admite no o {ACEPTA_EL_RIESGO}"
                ))
            }
        };
        c.depuracion = match var("TRAZE_NIVEL").as_deref() {
            None | Some("") | Some("info") => false,
            Some("depuracion") => true,
            Some(_) => return Err("TRAZE_NIVEL solo admite info o depuracion".into()),
        };
        c.comprobar()?;
        Ok(c)
    }

    pub fn comprobar(&self) -> Result<(), String> {
        if self.memoria / 2 < self.limites.bytes {
            return Err(
                "TRAZE_MEMORIA_ENTRADA_MB debe ser al menos el doble de TRAZE_MAX_CUERPO_MB".into(),
            );
        }
        Ok(())
    }

    /// Cálculos a la vez de un mismo cliente: deja libre la mitad para los demás.
    pub fn calculos_por_cliente(&self) -> usize {
        (self.concurrencia / 2).max(1)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn con(v: &[(&str, &str)]) -> Result<Config, String> {
        Config::del_entorno(|n| v.iter().find(|(k, _)| *k == n).map(|(_, v)| v.to_string()))
    }

    #[test]
    fn por_defecto_es_reducido_local_y_sin_clientes() {
        let c = con(&[]).unwrap();
        assert!(c.direccion.ip().is_loopback());
        assert_eq!(c.clientes.cuantos(), 0);
        assert_eq!(c.detalle, Detalle::Reducido);
        assert_eq!((c.admitidas, c.limites.bytes), (50, 256 << 20));
        let c = con(&[("TRAZE_CLIENTES", "/no/existe")]).unwrap();
        assert_eq!(c.clientes.cuantos(), 0);
    }

    #[test]
    fn el_puntaje_pide_aceptar_el_riesgo() {
        for v in ["si", "1", "true"] {
            assert!(con(&[("TRAZE_MOSTRAR_PUNTAJE", v)]).is_err());
        }
        let c = con(&[("TRAZE_MOSTRAR_PUNTAJE", ACEPTA_EL_RIESGO)]).unwrap();
        assert_eq!(c.detalle, Detalle::Completo);
    }

    #[test]
    fn ningun_limite_se_puede_quitar() {
        for n in [
            "TRAZE_MAX_CUERPO_MB",
            "TRAZE_MAX_PIXELES",
            "TRAZE_MAX_LADO",
            "TRAZE_CONCURRENCIA",
            "TRAZE_ADMITIDAS",
            "TRAZE_POR_CLIENTE",
            "TRAZE_MEMORIA_ENTRADA_MB",
            "TRAZE_TIEMPO_S",
            "TRAZE_CUPO_DETECCIONES",
            "TRAZE_CUPO_VENTANA_S",
            "TRAZE_MAX_CONTENIDOS",
        ] {
            for v in ["0", "-1", "", "x", "18446744073709551615"] {
                assert!(con(&[(n, v)]).is_err(), "{n}={v}");
            }
        }
        assert!(con(&[("TRAZE_MAX_CUERPO_MB", "600")]).is_err());
        assert!(con(&[("TRAZE_ADMITIDAS", "4")]).unwrap().por_cliente == 4);
    }
}
