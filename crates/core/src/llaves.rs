//! Llaves por cliente y token opaco del comprador.
//!
//! El motor nunca sabe quién es el comprador: recibe un token opaco y lo devuelve al detectar.
//! Cada cliente tiene su propia llave; las huellas de dos clientes son independientes.
//! Las llaves nunca se escriben en el repositorio (ver DEC-011).

/// Llave secreta de un cliente. Deriva semillas de ensanchado, plantilla y código de Tardos.
#[derive(Clone)]
#[allow(dead_code)] // se lee desde la E1 en `derivar`.
pub struct LlaveCliente([u8; 32]);

impl LlaveCliente {
    pub fn desde_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Deriva una semilla de 64 bits para un propósito y un contenido dados.
    /// E1: reemplazar por un derivador con mezcla criptográfica escrita a mano (DEC-011).
    pub fn derivar(&self, _proposito: &str, _contenido: u64) -> u64 {
        unimplemented!("E1: derivación de semillas por llave")
    }
}

impl std::fmt::Debug for LlaveCliente {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LlaveCliente(**oculta**)")
    }
}

/// Token opaco del comprador. Solo la plataforma cliente sabe a quién corresponde.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TokenComprador(pub String);
