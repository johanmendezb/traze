//! Clientes, accesos y llaves, leídos de un archivo externo. Nada de esto vive en la imagen ni en el
//! repositorio (DEC-011).
//!
//! ```text
//! # Los comentarios y las líneas vacías no cuentan.
//! operador HUELLA_SHA256
//! cliente tienda-a
//! acceso HUELLA_SHA256
//! llave activa traze1:2:HEX
//! llave anterior traze1:1:HEX
//! ```
//!
//! `traze keygen` crea las llaves y `traze keygen --acceso` los accesos. Del acceso solo se guarda su
//! huella. Un error dice la línea y nunca lo que trae.

use std::path::Path;

use traze_core::{llaves::iguales, sha256::sha256, IdContenido, LlaveCliente};

/// Llaves por cliente: cada una más sube el umbral y el tiempo de detección.
const LLAVES_MAXIMAS: usize = 16;

pub struct Cliente {
    /// Nombre no secreto. Sale en los logs.
    pub nombre: String,
    accesos: Vec<[u8; 32]>,
    /// La activa va primero; las demás solo detectan (DEC-018).
    llaves: Vec<LlaveCliente>,
}

impl Cliente {
    pub fn activa(&self) -> &LlaveCliente {
        &self.llaves[0]
    }
    pub fn llaves(&self) -> &[LlaveCliente] {
        &self.llaves
    }
}

#[derive(Default)]
pub struct Clientes {
    operadores: Vec<[u8; 32]>,
    lista: Vec<Cliente>,
}

/// Cliente a medio leer.
struct Abierto {
    linea: usize,
    nombre: String,
    accesos: Vec<[u8; 32]>,
    activa: Option<LlaveCliente>,
    anteriores: Vec<LlaveCliente>,
}

impl Clientes {
    /// Si el archivo no existe no hay clientes, y el servicio rechaza todo. Uno mal escrito o que
    /// cualquiera puede leer es un error: es mejor no arrancar que arrancar a medias.
    pub fn de_archivo(ruta: &Path) -> Result<Self, String> {
        let mal = |e| format!("no se pudo leer el archivo de clientes: {e}");
        let datos = match std::fs::metadata(ruta) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            r => r.map_err(mal)?,
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // El grupo se admite porque los orquestadores montan los secretos como root y un grupo.
            if datos.permissions().mode() & 0o007 != 0 {
                return Err(
                    "cualquiera puede abrir el archivo de clientes: usa permisos 0600".into(),
                );
            }
        }
        if datos.len() > 1 << 20 {
            return Err("el archivo de clientes pasa de 1 MB".into());
        }
        let mut texto = std::fs::read(ruta).map_err(mal)?;
        let r = std::str::from_utf8(&texto)
            .map_err(|_| "el archivo de clientes no es texto".to_string())
            .and_then(Self::de_texto);
        texto.fill(0);
        std::hint::black_box(&texto);
        r
    }

    pub fn de_texto(texto: &str) -> Result<Self, String> {
        let mut r = Self::default();
        let mut abierto: Option<Abierto> = None;
        for (i, linea) in texto.lines().enumerate() {
            let n = i + 1;
            let mal = |m: &str| format!("archivo de clientes, línea {n}: {m}");
            let p: Vec<&str> = linea.split_whitespace().collect();
            if p.is_empty() || p[0].starts_with('#') {
                continue;
            }
            let huella = |t: &str| {
                IdContenido::desde_hex(t)
                    .map(|c| c.0)
                    .map_err(|_| mal("la huella debe tener 64 caracteres hexadecimales"))
            };
            match (p.as_slice(), &mut abierto) {
                (["operador", h], _) => {
                    let h = huella(h)?;
                    r.operadores.push(h);
                }
                (["cliente", nombre], _) => {
                    if let Some(a) = abierto.take() {
                        r.cerrar(a)?;
                    }
                    let bien = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
                    if nombre.len() > 32 || !nombre.chars().all(bien) {
                        return Err(mal(
                            "el nombre admite 32 letras minúsculas, números y guiones",
                        ));
                    }
                    if r.lista.iter().any(|c| c.nombre == *nombre) {
                        return Err(mal("cliente repetido"));
                    }
                    abierto = Some(Abierto {
                        linea: n,
                        nombre: nombre.to_string(),
                        accesos: Vec::new(),
                        activa: None,
                        anteriores: Vec::new(),
                    });
                }
                (["acceso", h], Some(a)) => a.accesos.push(huella(h)?),
                (["llave", cual, k], Some(a)) => {
                    let k = LlaveCliente::desde_texto(k).map_err(|_| mal("llave inválida"))?;
                    match *cual {
                        "activa" if a.activa.is_none() => a.activa = Some(k),
                        "activa" => return Err(mal("el cliente ya tiene una llave activa")),
                        "anterior" => a.anteriores.push(k),
                        _ => return Err(mal("la llave debe ser activa o anterior")),
                    }
                }
                _ => return Err(mal("no se entiende")),
            }
        }
        if let Some(a) = abierto {
            r.cerrar(a)?;
        }
        r.comprobar()?;
        Ok(r)
    }

    fn cerrar(&mut self, a: Abierto) -> Result<(), String> {
        let mal = |m: &str| Err(format!("archivo de clientes, línea {}: {m}", a.linea));
        let Some(activa) = a.activa else {
            return mal("al cliente le falta su llave activa");
        };
        if a.accesos.is_empty() {
            return mal("al cliente le falta un acceso");
        }
        let mut llaves = vec![activa];
        llaves.extend(a.anteriores);
        if llaves.len() > LLAVES_MAXIMAS {
            return mal("el cliente tiene demasiadas llaves");
        }
        let mut ids: Vec<u8> = llaves.iter().map(|k| k.id().0).collect();
        ids.sort_unstable();
        if ids.windows(2).any(|p| p[0] == p[1]) {
            return mal("dos llaves del cliente tienen el mismo identificador");
        }
        self.lista.push(Cliente {
            nombre: a.nombre,
            accesos: a.accesos,
            llaves,
        });
        Ok(())
    }

    /// Una llave o un acceso compartidos entre dos clientes romperían el aislamiento.
    fn comprobar(&self) -> Result<(), String> {
        let llaves: Vec<_> = self.lista.iter().flat_map(|c| &c.llaves).collect();
        let accesos: Vec<_> = (self.lista.iter().flat_map(|c| &c.accesos))
            .chain(&self.operadores)
            .collect();
        for (i, k) in llaves.iter().enumerate() {
            if llaves[..i].iter().any(|o| o.mismo_secreto(k)) {
                return Err("archivo de clientes: hay una llave repetida".into());
            }
        }
        for (i, h) in accesos.iter().enumerate() {
            if accesos[..i].contains(h) {
                return Err("archivo de clientes: hay un acceso repetido".into());
            }
        }
        Ok(())
    }

    pub fn cuantos(&self) -> usize {
        self.lista.len()
    }

    pub fn cliente(&self, i: usize) -> &Cliente {
        &self.lista[i]
    }

    /// Compara con todos los accesos, sin parar en el que coincide: el tiempo no dice cuál era.
    pub fn autenticar(&self, acceso: &[u8]) -> Option<usize> {
        let h = sha256(acceso);
        let mut hallado = None;
        for (i, c) in self.lista.iter().enumerate() {
            for a in &c.accesos {
                if iguales(a, &h) {
                    hallado = Some(i);
                }
            }
        }
        hallado
    }

    pub fn es_operador(&self, acceso: &[u8]) -> bool {
        let h = sha256(acceso);
        (self.operadores.iter()).fold(false, |r, o| r | iguales(o, &h))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use traze_core::sha256::hex;

    fn huella(t: &str) -> String {
        hex(&sha256(t.as_bytes()))
    }

    fn llave(id: u8, n: u8) -> String {
        format!("traze1:{id}:{}", hex(&[n; 32]))
    }

    #[test]
    fn lee_clientes_con_rotacion() {
        let t = format!(
            "# prueba\noperador {}\n\ncliente a\nacceso {}\nacceso {}\nllave anterior {}\nllave activa {}\ncliente b\nacceso {}\nllave activa {}\n",
            huella("op"), huella("a1"), huella("a2"), llave(1, 1), llave(2, 2), huella("b"), llave(1, 3)
        );
        let c = Clientes::de_texto(&t).unwrap();
        assert_eq!(c.cuantos(), 2);
        assert_eq!(c.autenticar(b"a1"), Some(0));
        assert_eq!(c.autenticar(b"a2"), Some(0));
        assert_eq!(c.autenticar(b"b"), Some(1));
        assert_eq!(c.autenticar(b"op"), None);
        assert_eq!(c.autenticar(b""), None);
        assert!(c.es_operador(b"op") && !c.es_operador(b"a1"));
        assert_eq!(c.cliente(0).activa().id().0, 2);
        assert_eq!(c.cliente(0).llaves().len(), 2);
    }

    #[test]
    fn rechaza_archivos_mal_escritos_sin_repetir_el_secreto() {
        let (h, h2) = (huella("a"), huella("b"));
        let (k, k2) = (llave(1, 0xC7), llave(2, 0xC7));
        let secreto = hex(&[0xC7; 32]);
        for (t, que) in [
            (format!("acceso {h}"), "línea 1"),
            (format!("cliente a\nacceso {h}"), "llave activa"),
            (format!("cliente a\nllave activa {k}"), "acceso"),
            (format!("cliente a\nacceso {h}\nllave activa {k}0"), "llave inválida"),
            (format!("cliente a\nacceso {h}\nllave vieja {k}"), "activa o anterior"),
            (format!("cliente a\nacceso {secreto}1\nllave activa {k}"), "huella"),
            (format!("cliente a\nacceso {h}\nllave activa {k}\nllave activa {k2}"), "ya tiene"),
            (format!("cliente a\nacceso {h}\nllave activa {k}\nllave anterior {k}"), "mismo identificador"),
            (format!("cliente a\nacceso {h}\nllave activa {k}\ncliente b\nacceso {h2}\nllave activa {k2}"), "llave repetida"),
            (format!("operador {h}\ncliente a\nacceso {h}\nllave activa {k}"), "acceso repetido"),
            (format!("cliente a\nacceso {h}\nllave activa {k}\ncliente a"), "cliente repetido"),
            ("cliente Ñandú".to_string(), "nombre"),
            (secreto.clone(), "no se entiende"),
        ] {
            let Err(e) = Clientes::de_texto(&t) else {
                panic!("se aceptó: {que}")
            };
            assert!(e.contains(que), "{e}");
            assert!(!e.contains(&secreto), "{e}");
        }
    }
}
