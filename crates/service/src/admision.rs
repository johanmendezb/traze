//! Cuántas peticiones entran y cuántas detecciones le quedan a cada cliente. Todo estado va por cliente
//! (E11-T014).

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

/// Un pánico con el candado tomado no puede dejar el servicio inservible.
pub fn tomar<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone, Copy, Default)]
struct Uso {
    peticiones: usize,
    bytes: u64,
}

struct Usos {
    total: Uso,
    por_cliente: Vec<Uso>,
}

/// Peticiones y bytes de cuerpos dentro del servicio. Se reserva antes de leer el cuerpo.
pub struct Admision {
    usos: Mutex<Usos>,
    admitidas: usize,
    por_cliente: usize,
    memoria: u64,
}

/// Lugar de una petición. Se libera al soltarlo, y un cálculo lo conserva hasta terminar aunque la
/// respuesta ya haya salido.
pub struct Lugar {
    admision: Arc<Admision>,
    cliente: usize,
    bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lleno {
    Cliente,
    Servicio,
}

impl Admision {
    pub fn nueva(clientes: usize, admitidas: usize, por_cliente: usize, memoria: u64) -> Arc<Self> {
        Arc::new(Self {
            usos: Mutex::new(Usos {
                total: Uso::default(),
                por_cliente: vec![Uso::default(); clientes],
            }),
            admitidas,
            por_cliente,
            memoria,
        })
    }

    pub fn entrar(self: &Arc<Self>, cliente: usize, bytes: u64) -> Result<Lugar, Lleno> {
        let mut u = tomar(&self.usos);
        let c = u.por_cliente[cliente];
        if c.peticiones >= self.por_cliente || c.bytes + bytes > self.memoria / 2 {
            return Err(Lleno::Cliente);
        }
        if u.total.peticiones >= self.admitidas || u.total.bytes + bytes > self.memoria {
            return Err(Lleno::Servicio);
        }
        for x in [cliente, usize::MAX] {
            let x = if x == usize::MAX {
                &mut u.total
            } else {
                &mut u.por_cliente[x]
            };
            x.peticiones += 1;
            x.bytes += bytes;
        }
        Ok(Lugar {
            admision: self.clone(),
            cliente,
            bytes,
        })
    }

    pub fn dentro(&self) -> usize {
        tomar(&self.usos).total.peticiones
    }
}

impl Drop for Lugar {
    fn drop(&mut self) {
        let mut u = tomar(&self.admision.usos);
        u.total.peticiones -= 1;
        u.total.bytes -= self.bytes;
        let c = &mut u.por_cliente[self.cliente];
        c.peticiones -= 1;
        c.bytes -= self.bytes;
    }
}

/// Detecciones por cliente en una ventana que se desliza: no hay un instante en el que se pueda gastar el
/// doble. Vive en memoria, así que un reinicio la pone en cero.
pub struct Cupos {
    usadas: Vec<Mutex<VecDeque<Instant>>>,
    cupo: usize,
    ventana: Duration,
}

impl Cupos {
    pub fn nuevos(clientes: usize, cupo: usize, ventana: Duration) -> Self {
        Self {
            usadas: (0..clientes).map(|_| Mutex::default()).collect(),
            cupo,
            ventana,
        }
    }

    fn vigentes(&self, cliente: usize, ahora: Instant) -> MutexGuard<'_, VecDeque<Instant>> {
        let mut v = tomar(&self.usadas[cliente]);
        while v
            .front()
            .is_some_and(|t| ahora.duration_since(*t) >= self.ventana)
        {
            v.pop_front();
        }
        v
    }

    fn queda(&self, v: &VecDeque<Instant>, ahora: Instant) -> Result<(), Duration> {
        match v.front() {
            Some(t) if v.len() >= self.cupo => Err(self.ventana - ahora.duration_since(*t)),
            _ => Ok(()),
        }
    }

    /// Si queda cupo, sin gastarlo. El error dice cuánto falta para la siguiente.
    pub fn comprobar(&self, cliente: usize, ahora: Instant) -> Result<(), Duration> {
        self.queda(&self.vigentes(cliente, ahora), ahora)
    }

    pub fn gastar(&self, cliente: usize, ahora: Instant) -> Result<(), Duration> {
        let mut v = self.vigentes(cliente, ahora);
        self.queda(&v, ahora)?;
        v.push_back(ahora);
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn topes_de_peticiones_y_bytes() {
        let a = Admision::nueva(3, 3, 2, 100);
        let uno = a.entrar(0, 10).ok().unwrap();
        let _dos = a.entrar(0, 10).ok().unwrap();
        assert_eq!(a.entrar(0, 0).err(), Some(Lleno::Cliente));
        assert_eq!(a.entrar(1, 51).err(), Some(Lleno::Cliente));
        let _tres = a.entrar(1, 50).ok().unwrap();
        assert_eq!(a.entrar(2, 0).err(), Some(Lleno::Servicio));
        drop(uno);
        assert_eq!(a.entrar(2, 50).err(), Some(Lleno::Servicio));
        assert!(a.entrar(2, 40).is_ok());
        assert_eq!(a.dentro(), 2);
    }

    #[test]
    fn el_cupo_se_desliza_y_no_se_comparte() {
        let v = Duration::from_secs(100);
        let c = Cupos::nuevos(2, 2, v);
        let t = Instant::now();
        let s = |n| t + Duration::from_secs(n);
        assert!(c.gastar(0, s(0)).is_ok() && c.gastar(0, s(60)).is_ok());
        assert_eq!(c.gastar(0, s(70)), Err(Duration::from_secs(30)));
        assert_eq!(c.comprobar(0, s(99)), Err(Duration::from_secs(1)));
        assert!(c.comprobar(1, s(70)).is_ok());
        // Sale la primera y sigue contando la segunda.
        assert!(c.gastar(0, s(100)).is_ok());
        assert!(c.gastar(0, s(101)).is_err());
    }
}
