//! Lector y escritor Y4M (YUV4MPEG2) escritos a mano (DEC-014): 4:2:0 de 8 bits, progresivo.
//!
//! La entrada no es de fiar. La cabecera se valida contra los límites de DEC-024 antes de reservar nada,
//! y el búfer de un cuadro crece con los bytes que llegan, no con los que la cabecera promete.
//! La cabecera y la línea de cada cuadro se guardan tal cual: leer y volver a escribir da los mismos bytes.

use std::io::{BufRead, Read, Seek, SeekFrom, Write};

use crate::{entrada::Limites, Error, PlanoY, Resultado};

const FIRMA: &[u8] = b"YUV4MPEG2";
/// Bytes máximos de la línea de cabecera y de la línea de cada cuadro, sin el salto.
pub(crate) const LINEA_MAXIMA: usize = 1024;

/// Qué valores de Y corresponden a negro y blanco.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Rango {
    /// 16 a 235, lo normal en video.
    Limitado,
    /// 0 a 255.
    Completo,
}

impl Rango {
    /// Valor del negro y niveles de Y por nivel de luminancia de 0 a 255.
    pub(crate) fn escala(self) -> (f32, f32) {
        match self {
            Rango::Limitado => (16.0, 219.0 / 255.0),
            Rango::Completo => (0.0, 1.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cabecera {
    pub ancho: usize,
    pub alto: usize,
    /// Cuadros por segundo como fracción. 0:0 si el archivo no lo dice.
    pub(crate) fps_num: u32,
    pub(crate) fps_den: u32,
    pub rango: Rango,
    /// La línea original, sin el salto.
    linea: Vec<u8>,
}

fn mal(m: &str) -> Error {
    Error::FormatoInvalido(format!("Y4M: {m}"))
}

impl Cabecera {
    pub fn nueva(ancho: usize, alto: usize, fps: (u32, u32), rango: Rango) -> Resultado<Self> {
        let r = match rango {
            Rango::Limitado => "LIMITED",
            Rango::Completo => "FULL",
        };
        let linea = format!(
            "YUV4MPEG2 W{ancho} H{alto} F{}:{} Ip A1:1 C420mpeg2 XCOLORRANGE={r}",
            fps.0, fps.1
        );
        Self::de_linea(linea.as_bytes(), &Limites::default())
    }

    /// Interpreta la línea de cabecera, ya sin el salto.
    pub(crate) fn de_linea(linea: &[u8], limites: &Limites) -> Resultado<Self> {
        let resto = linea
            .strip_prefix(FIRMA)
            .ok_or_else(|| mal("falta la firma YUV4MPEG2"))?;
        if !resto.is_empty() && resto[0] != b' ' {
            return Err(mal("falta la firma YUV4MPEG2"));
        }
        let (mut ancho, mut alto, mut fps) = (None, None, None);
        let mut color: Option<&[u8]> = None;
        let mut rango = None;
        for campo in resto.split(|b| *b == b' ').filter(|c| !c.is_empty()) {
            let (clave, valor) = (campo[0], &campo[1..]);
            match clave {
                b'W' | b'H' => {
                    let d = if clave == b'W' { &mut ancho } else { &mut alto };
                    let v = numero(valor).filter(|v| *v > 0);
                    let v = v.ok_or_else(|| mal("dimensión inválida"))?;
                    if d.replace(v).is_some() {
                        return Err(mal("dimensión repetida"));
                    }
                }
                b'F' => {
                    let mut p = valor.splitn(2, |b| *b == b':');
                    let mut n = || p.next().and_then(numero).and_then(|v| v.try_into().ok());
                    match (n(), n()) {
                        (Some(a), Some(b)) => fps = Some((a, b)),
                        _ => return Err(mal("cuadros por segundo inválidos")),
                    }
                }
                b'C' if color.replace(valor).is_some() => return Err(mal("color repetido")),
                b'I' if !matches!(valor, b"p" | b"?") => {
                    return Err(Error::NoSoportado("Y4M entrelazado".into()))
                }
                b'X' if valor == b"COLORRANGE=FULL" => rango = Some(Rango::Completo),
                b'X' if valor == b"COLORRANGE=LIMITED" => rango = Some(Rango::Limitado),
                _ => {} // Proporción del píxel y extensiones: se conservan en la línea.
            }
        }
        // Sin campo de color, el formato es 4:2:0 de 8 bits.
        let color = color.unwrap_or(b"420");
        if !matches!(color, b"420" | b"420jpeg" | b"420mpeg2" | b"420paldv") {
            return Err(Error::NoSoportado(format!(
                "Y4M C{}; solo 4:2:0 de 8 bits",
                String::from_utf8_lossy(&color[..color.len().min(16)])
            )));
        }
        let (Some(ancho), Some(alto)) = (ancho, alto) else {
            return Err(mal("falta el ancho o el alto"));
        };
        limites.comprobar_lados(ancho, alto)?;
        let (fps_num, fps_den) = fps.unwrap_or((0, 0));
        Ok(Self {
            ancho: ancho as usize,
            alto: alto as usize,
            fps_num,
            fps_den,
            rango: rango.unwrap_or(Rango::Limitado),
            linea: linea.to_vec(),
        })
    }

    /// Bytes de Y y de cada plano de color.
    fn planos(&self) -> (usize, usize) {
        // Saturan porque `ancho` y `alto` son públicos.
        let c = (self.ancho.div_ceil(2)).saturating_mul(self.alto.div_ceil(2));
        (self.ancho.saturating_mul(self.alto), c)
    }

    pub fn bytes_por_cuadro(&self) -> usize {
        let (y, c) = self.planos();
        y.saturating_add(c.saturating_mul(2))
    }
}

/// Entero decimal sin signo, hasta 10 cifras.
fn numero(b: &[u8]) -> Option<u64> {
    if b.is_empty() || b.len() > 10 || !b.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(b.iter().fold(0, |s, c| 10 * s + (c - b'0') as u64))
}

/// Tamaño máximo de un cuadro que se reserva de una vez.
const BYTES_DE_CUADRO: usize = 1 << 31;

/// Un cuadro. Se reutiliza entre lecturas para no reservar memoria en cada una.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cuadro {
    /// Lo que sigue a `FRAME` en su línea.
    parametros: Vec<u8>,
    /// Y, U y V seguidos.
    pub datos: Vec<u8>,
}

impl Cuadro {
    /// Cuadro en cero. Una cabecera cambiada a mano que pida un cuadro imposible da uno vacío.
    pub fn nuevo(cab: &Cabecera) -> Self {
        let n = cab.bytes_por_cuadro();
        Self {
            parametros: Vec::new(),
            datos: vec![0; if n <= BYTES_DE_CUADRO { n } else { 0 }],
        }
    }

    pub fn planos<'a>(&'a self, cab: &Cabecera) -> (&'a [u8], &'a [u8], &'a [u8]) {
        let (n, c) = cab.planos();
        // Con una cabecera que no es la del cuadro, los planos salen recortados.
        let (y, uv) = self.datos.split_at(n.min(self.datos.len()));
        let (u, v) = uv.split_at(c.min(uv.len()));
        (y, u, v)
    }

    pub fn y_mut(&mut self, cab: &Cabecera) -> &mut [u8] {
        let n = cab.planos().0.min(self.datos.len());
        &mut self.datos[..n]
    }

    /// Luminancia de 0 a 255, la misma escala que usa la detección de imágenes.
    pub(crate) fn luma(&self, cab: &Cabecera) -> PlanoY {
        a_luma(self.planos(cab).0, cab.ancho, cab.alto, cab.rango)
    }

    /// Memoria que retiene este cuadro.
    pub fn capacidad(&self) -> usize {
        self.parametros.capacity() + self.datos.capacity()
    }
}

/// Pasa un plano Y de 8 bits a luminancia de 0 a 255.
pub fn a_luma(y: &[u8], ancho: usize, alto: usize, rango: Rango) -> PlanoY {
    let (negro, k) = rango.escala();
    let f = 1.0 / k;
    PlanoY {
        ancho,
        alto,
        datos: y.iter().map(|v| (*v as f32 - negro) * f).collect(),
    }
}

/// Lee hasta un salto de línea. `None` si no queda nada.
fn leer_linea<R: BufRead>(r: &mut R, linea: &mut Vec<u8>) -> Resultado<Option<()>> {
    linea.clear();
    r.by_ref()
        .take(LINEA_MAXIMA as u64 + 1)
        .read_until(b'\n', linea)?;
    match linea.last() {
        None => Ok(None),
        Some(b'\n') => {
            linea.pop();
            Ok(Some(()))
        }
        _ if linea.len() > LINEA_MAXIMA => Err(Error::Limite(format!(
            "Y4M: una línea pasa de {LINEA_MAXIMA} bytes"
        ))),
        _ => Err(mal("línea sin terminar")),
    }
}

fn parametros_de(linea: &[u8]) -> Resultado<&[u8]> {
    match linea.strip_prefix(b"FRAME") {
        Some(p) if p.is_empty() || p[0] == b' ' => Ok(p),
        _ => Err(mal("se esperaba FRAME")),
    }
}

/// Lector en streaming: un cuadro en memoria a la vez.
pub struct Lector<R> {
    r: R,
    cab: Cabecera,
    limites: Limites,
    leidos: u64,
    linea: Vec<u8>,
}

impl<R: BufRead> Lector<R> {
    pub fn nuevo(mut r: R, limites: Limites) -> Resultado<Self> {
        let mut linea = Vec::new();
        leer_linea(&mut r, &mut linea)?.ok_or_else(|| mal("archivo vacío"))?;
        let cab = Cabecera::de_linea(&linea, &limites)?;
        Ok(Self {
            r,
            cab,
            limites,
            leidos: 0,
            linea,
        })
    }

    pub fn cabecera(&self) -> &Cabecera {
        &self.cab
    }

    /// Lee el siguiente cuadro en `c`. Falso si el archivo terminó.
    pub fn siguiente(&mut self, c: &mut Cuadro) -> Resultado<bool> {
        if leer_linea(&mut self.r, &mut self.linea)?.is_none() {
            return Ok(false);
        }
        c.parametros.clear();
        c.parametros.extend_from_slice(parametros_de(&self.linea)?);
        self.leidos += 1;
        self.limites.comprobar_cuadros(self.leidos)?;
        let n = self.cab.bytes_por_cuadro();
        c.datos.clear();
        self.r.by_ref().take(n as u64).read_to_end(&mut c.datos)?;
        if c.datos.len() < n {
            return Err(mal("el último cuadro está incompleto"));
        }
        Ok(true)
    }
}

/// Escritor en streaming.
pub struct Escritor<W> {
    w: W,
}

impl<W: Write> Escritor<W> {
    pub fn nuevo(mut w: W, cab: &Cabecera) -> Resultado<Self> {
        w.write_all(&cab.linea)?;
        w.write_all(b"\n")?;
        Ok(Self { w })
    }

    pub fn escribir(&mut self, c: &Cuadro) -> Resultado<()> {
        self.w.write_all(b"FRAME")?;
        self.w.write_all(&c.parametros)?;
        self.w.write_all(b"\n")?;
        self.w.write_all(&c.datos)?;
        Ok(())
    }

    pub fn terminar(mut self) -> Resultado<W> {
        self.w.flush()?;
        Ok(self.w)
    }
}

/// Acceso a cualquier cuadro sin cargar el clip: solo guarda dónde empieza cada uno.
pub struct Indexado<R> {
    r: R,
    cab: Cabecera,
    inicios: Vec<u64>,
    cuadro: Cuadro,
}

impl<R: BufRead + Seek> Indexado<R> {
    pub fn nuevo(r: R, limites: Limites) -> Resultado<Self> {
        let mut l = Lector::nuevo(r, limites)?;
        let n = l.cab.bytes_por_cuadro() as u64;
        let mut pos = l.r.stream_position()?;
        let fin = l.r.seek(SeekFrom::End(0))?;
        l.r.seek(SeekFrom::Start(pos))?;
        let mut inicios = Vec::new();
        while leer_linea(&mut l.r, &mut l.linea)?.is_some() {
            parametros_de(&l.linea)?;
            pos += l.linea.len() as u64 + 1;
            if fin.saturating_sub(pos) < n {
                return Err(mal("el último cuadro está incompleto"));
            }
            inicios.push(pos);
            limites.comprobar_cuadros(inicios.len() as u64)?;
            pos += n;
            l.r.seek(SeekFrom::Start(pos))?;
        }
        Ok(Self {
            r: l.r,
            cab: l.cab,
            inicios,
            cuadro: Cuadro::default(),
        })
    }

    pub fn cabecera(&self) -> &Cabecera {
        &self.cab
    }
}

impl<R: BufRead + Seek> super::Clip for Indexado<R> {
    fn cuadros(&self) -> usize {
        self.inicios.len()
    }

    fn luma(&mut self, i: usize) -> Resultado<PlanoY> {
        let inicio = *self
            .inicios
            .get(i)
            .ok_or_else(|| mal("cuadro fuera del clip"))?;
        self.r.seek(SeekFrom::Start(inicio))?;
        let n = self.cab.bytes_por_cuadro();
        self.cuadro.datos.clear();
        let leidos = self.r.by_ref().take(n as u64);
        let mut leidos = leidos;
        leidos.read_to_end(&mut self.cuadro.datos)?;
        if self.cuadro.datos.len() < n {
            return Err(mal("el archivo cambió mientras se leía"));
        }
        Ok(self.cuadro.luma(&self.cab))
    }
}

#[cfg(test)]
mod pruebas {
    use super::super::Clip;
    use super::*;
    use crate::{propiedad, prueba::exigir, rng::Rng};
    use std::io::Cursor;

    fn leer_todo(b: &[u8]) -> Resultado<(Cabecera, Vec<Cuadro>)> {
        let mut l = Lector::nuevo(Cursor::new(b), Limites::default())?;
        let (mut v, mut c) = (Vec::new(), Cuadro::default());
        while l.siguiente(&mut c)? {
            v.push(c.clone());
        }
        Ok((l.cabecera().clone(), v))
    }

    fn escribir_todo(cab: &Cabecera, v: &[Cuadro]) -> Vec<u8> {
        let mut e = Escritor::nuevo(Vec::new(), cab).unwrap();
        v.iter().for_each(|c| e.escribir(c).unwrap());
        e.terminar().unwrap()
    }

    #[test]
    fn ida_y_vuelta_byte_a_byte() {
        const COLAS: [&str; 5] = [
            "",
            " F30000:1001 Ip A1:1 C420jpeg",
            " C420mpeg2  XCOLORRANGE=FULL Xotra=\u{e9}",
            " F0:0 I? A0:0 C420paldv",
            " C420",
        ];
        propiedad!(
            "y4m ida y vuelta",
            2000,
            |g| (
                (g.entero(1, 40) as u32, g.entero(1, 40) as u32),
                (g.entero(0, 1 << 20), g.entero(0, 5) as u32)
            ),
            |&((w, h), (s, n)): &((u32, u32), (u64, u32))| {
                if w == 0 || h == 0 {
                    return Ok(());
                }
                let mut r = Rng::con_semilla(s);
                let cola = COLAS[s as usize % 5];
                let mut b = format!("YUV4MPEG2 W{w} H{h}{cola}\n").into_bytes();
                let bytes = (w * h + 2 * w.div_ceil(2) * h.div_ceil(2)) as usize;
                for k in 0..n {
                    b.extend_from_slice(if k % 2 == 0 {
                        b"FRAME\n"
                    } else {
                        b"FRAME Ip X\n"
                    });
                    b.extend((0..bytes).map(|_| r.siguiente() as u8));
                }
                let (cab, v) = leer_todo(&b).map_err(|e| e.to_string())?;
                exigir(v.len() == n as usize, "número de cuadros")?;
                exigir(escribir_todo(&cab, &v) == b, "bytes distintos")?;
                let mut i = Indexado::nuevo(Cursor::new(&b), Limites::default())
                    .map_err(|e| e.to_string())?;
                exigir(i.cuadros() == v.len(), "índice")?;
                for k in (0..v.len()).rev() {
                    exigir(i.luma(k).unwrap() == v[k].luma(&cab), "acceso directo")?;
                }
                Ok(())
            }
        );
    }

    #[test]
    fn rechaza_variantes_con_error_tipado() {
        for c in [
            "420p10", "420p12", "422", "444", "444alpha", "mono", "411", "mono16", "420p16", "",
        ] {
            let b = format!("YUV4MPEG2 W16 H16 C{c}\n");
            let e = leer_todo(b.as_bytes());
            assert!(matches!(e, Err(Error::NoSoportado(_))), "{c}: {e:?}");
        }
        for i in ["t", "b", "m"] {
            let b = format!("YUV4MPEG2 W16 H16 I{i}\n");
            assert!(matches!(
                leer_todo(b.as_bytes()),
                Err(Error::NoSoportado(_))
            ));
        }
    }

    #[test]
    fn rechaza_dimensiones_enormes_y_lineas_largas() {
        for d in ["W100000 H10000", "W20001 H1", "W15000 H15000"] {
            let b = format!("YUV4MPEG2 {d}\nFRAME\n");
            assert!(matches!(leer_todo(b.as_bytes()), Err(Error::Limite(_))));
        }
        let mut b = b"YUV4MPEG2 W16 H16 X".to_vec();
        b.extend([b'a'; 5000]);
        assert!(matches!(leer_todo(&b), Err(Error::Limite(_))));
    }

    #[test]
    fn rechaza_demasiados_cuadros() {
        let l = Limites {
            cuadros: 2,
            ..Limites::default()
        };
        let mut b = b"YUV4MPEG2 W2 H2\n".to_vec();
        for _ in 0..3 {
            b.extend(b"FRAME\n123456");
        }
        assert!(matches!(
            Indexado::nuevo(Cursor::new(&b), l),
            Err(Error::Limite(_))
        ));
        let mut l = Lector::nuevo(Cursor::new(&b), l).unwrap();
        let mut c = Cuadro::default();
        assert!(l.siguiente(&mut c).unwrap() && l.siguiente(&mut c).unwrap());
        assert!(matches!(l.siguiente(&mut c), Err(Error::Limite(_))));
    }

    /// Una cabecera válida de 100 MP sin datos no reserva los 150 MB que promete.
    #[test]
    fn la_memoria_crece_con_lo_que_llega() {
        let b = b"YUV4MPEG2 W10000 H10000\nFRAME\nabc";
        let mut l = Lector::nuevo(Cursor::new(b), Limites::default()).unwrap();
        let mut c = Cuadro::default();
        assert!(matches!(
            l.siguiente(&mut c),
            Err(Error::FormatoInvalido(_))
        ));
        assert!(c.capacidad() < 4096, "{}", c.capacidad());
    }

    #[test]
    fn rechaza_basura() {
        for b in [
            &b""[..],
            b"\n",
            b"YUV4MPEG2",
            b"YUV4MPEG2\n",
            b"YUV4MPEG2X W2 H2\n",
            b"YUV4MPEG2 W2\n",
            b"YUV4MPEG2 W0 H2\n",
            b"YUV4MPEG2 W-2 H2\n",
            b"YUV4MPEG2 W2 W2 H2\n",
            b"YUV4MPEG2 W2 H2 F30\n",
            b"YUV4MPEG2 W2 H2 F99999999999:1\n",
            b"YUV4MPEG2 W2 H2\nFRAMES\n123456",
            b"YUV4MPEG2 W2 H2\nFRAME\n12345",
            b"YUV4MPEG2 W2 H2\nFRAME\n1234567",
        ] {
            assert!(
                matches!(leer_todo(b), Err(Error::FormatoInvalido(_))),
                "{}",
                String::from_utf8_lossy(b)
            );
        }
    }

    #[test]
    fn luma_limitada_y_completa() {
        let l = a_luma(&[16, 235], 2, 1, Rango::Limitado).datos;
        assert!(l[0].abs() < 1e-3 && (l[1] - 255.0).abs() < 1e-3);
        assert_eq!(a_luma(&[0, 255], 2, 1, Rango::Completo).datos, [0.0, 255.0]);
    }
}
