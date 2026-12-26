//! Escritura mínima de JSON. El lector solo existe para las pruebas.

/// Cadena entre comillas y escapada.
pub fn cadena(t: &str) -> String {
    let mut s = String::with_capacity(t.len() + 2);
    s.push('"');
    for c in t.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            c if c < ' ' || c == '\u{7f}' => s.push_str(&format!("\\u{:04x}", c as u32)),
            c => s.push(c),
        }
    }
    s.push('"');
    s
}

/// Número, o `null` si no es finito.
pub(crate) fn numero(v: f64) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "null".into()
    }
}

#[cfg(any(test, feature = "arnes"))]
pub use lector::{leer, validar, Valor};

#[cfg(any(test, feature = "arnes"))]
mod lector {
    /// Los objetos conservan el orden.
    #[derive(Clone, Debug, PartialEq)]
    #[non_exhaustive]
    pub enum Valor {
        Nulo,
        Logico(bool),
        Numero(f64),
        Cadena(String),
        Lista(Vec<Valor>),
        Objeto(Vec<(String, Valor)>),
    }

    impl Valor {
        pub fn campo(&self, n: &str) -> Option<&Valor> {
            match self {
                Self::Objeto(v) => v.iter().find(|(k, _)| k == n).map(|(_, v)| v),
                _ => None,
            }
        }
        pub fn texto(&self) -> Option<&str> {
            match self {
                Self::Cadena(s) => Some(s),
                _ => None,
            }
        }
        pub fn lista(&self) -> &[Valor] {
            match self {
                Self::Lista(v) => v,
                _ => &[],
            }
        }
        fn tipo(&self) -> &'static str {
            match self {
                Self::Nulo => "null",
                Self::Logico(_) => "boolean",
                Self::Numero(_) => "number",
                Self::Cadena(_) => "string",
                Self::Lista(_) => "array",
                Self::Objeto(_) => "object",
            }
        }
    }

    struct Lector<'a> {
        b: &'a [u8],
        i: usize,
        hondo: usize,
    }

    /// Listas y objetos anidados que se aceptan. Sin tope, un texto con miles de corchetes agota la pila.
    const PROFUNDIDAD_MAXIMA: usize = 128;

    pub fn leer(t: &str) -> Result<Valor, String> {
        let mut l = Lector {
            b: t.as_bytes(),
            i: 0,
            hondo: 0,
        };
        let v = l.valor()?;
        l.blancos();
        if l.i < l.b.len() {
            return Err(format!("sobra texto en {}", l.i));
        }
        Ok(v)
    }

    impl Lector<'_> {
        fn blancos(&mut self) {
            while self.b.get(self.i).is_some_and(u8::is_ascii_whitespace) {
                self.i += 1;
            }
        }
        fn pasar(&mut self, c: u8) -> Result<(), String> {
            self.blancos();
            if self.b.get(self.i) != Some(&c) {
                return Err(format!("se esperaba {:?} en {}", c as char, self.i));
            }
            self.i += 1;
            Ok(())
        }
        fn sigue(&mut self, c: u8) -> bool {
            self.pasar(c).is_ok()
        }
        fn valor(&mut self) -> Result<Valor, String> {
            if self.hondo == PROFUNDIDAD_MAXIMA {
                return Err("demasiados niveles".into());
            }
            self.hondo += 1;
            let v = self.valor_aqui();
            self.hondo -= 1;
            v
        }
        fn valor_aqui(&mut self) -> Result<Valor, String> {
            self.blancos();
            for (t, v) in [
                ("null", Valor::Nulo),
                ("true", Valor::Logico(true)),
                ("false", Valor::Logico(false)),
            ] {
                if self.b[self.i..].starts_with(t.as_bytes()) {
                    self.i += t.len();
                    return Ok(v);
                }
            }
            match self.b.get(self.i) {
                Some(b'"') => self.cadena().map(Valor::Cadena),
                Some(b'[') => {
                    self.i += 1;
                    let mut v = Vec::new();
                    if self.sigue(b']') {
                        return Ok(Valor::Lista(v));
                    }
                    loop {
                        v.push(self.valor()?);
                        if !self.sigue(b',') {
                            break;
                        }
                    }
                    self.pasar(b']')?;
                    Ok(Valor::Lista(v))
                }
                Some(b'{') => {
                    self.i += 1;
                    let mut v: Vec<(String, Valor)> = Vec::new();
                    if self.sigue(b'}') {
                        return Ok(Valor::Objeto(v));
                    }
                    loop {
                        self.blancos();
                        let k = self.cadena()?;
                        self.pasar(b':')?;
                        if v.iter().any(|(a, _)| *a == k) {
                            return Err(format!("campo {k} repetido"));
                        }
                        v.push((k, self.valor()?));
                        if !self.sigue(b',') {
                            break;
                        }
                    }
                    self.pasar(b'}')?;
                    Ok(Valor::Objeto(v))
                }
                _ => {
                    let ini = self.i;
                    while (self.b.get(self.i)).is_some_and(|c| b"+-.eE0123456789".contains(c)) {
                        self.i += 1;
                    }
                    let t = std::str::from_utf8(&self.b[ini..self.i]).unwrap_or("");
                    t.parse()
                        .map(Valor::Numero)
                        .map_err(|_| format!("valor inválido en {ini}"))
                }
            }
        }
        fn cadena(&mut self) -> Result<String, String> {
            self.pasar(b'"')?;
            let mut v = Vec::new();
            loop {
                let c = *self.b.get(self.i).ok_or("cadena sin cerrar")?;
                self.i += 1;
                match c {
                    b'"' => return String::from_utf8(v).map_err(|e| e.to_string()),
                    b'\\' => {
                        let e = *self.b.get(self.i).ok_or("escape sin terminar")?;
                        self.i += 1;
                        match e {
                            b'n' => v.push(b'\n'),
                            b'"' | b'\\' | b'/' => v.push(e),
                            b'u' => {
                                let h = self.b.get(self.i..self.i + 4).ok_or("escape corto")?;
                                self.i += 4;
                                let h = std::str::from_utf8(h).map_err(|e| e.to_string())?;
                                let n = u32::from_str_radix(h, 16).map_err(|e| e.to_string())?;
                                let c = char::from_u32(n).ok_or("escape inválido")?;
                                v.extend_from_slice(c.to_string().as_bytes());
                            }
                            _ => return Err("escape desconocido".into()),
                        }
                    }
                    c if c < b' ' => return Err("control sin escapar".into()),
                    c => v.push(c),
                }
            }
        }
    }

    /// Valida contra la parte de JSON Schema que usa el repositorio: `type`, `const`, `required`,
    /// `properties`, `additionalProperties: false`, `items`, `minLength` y `maxLength`. Una regla que no
    /// conoce es un error, para que el esquema no prometa algo que nadie comprueba.
    pub fn validar(v: &Valor, esquema: &Valor) -> Result<(), String> {
        let Valor::Objeto(reglas) = esquema else {
            return Err("el esquema debe ser un objeto".into());
        };
        for (regla, r) in reglas {
            let bien = match regla.as_str() {
                "$schema" | "$id" | "title" | "description" => true,
                "type" => {
                    let entero = matches!(v, Valor::Numero(n) if n.fract() == 0.0);
                    let es = |t: &Valor| {
                        t.texto() == Some(v.tipo()) || t.texto() == Some("integer") && entero
                    };
                    es(r) || r.lista().iter().any(es)
                }
                "const" => v == r,
                "minLength" | "maxLength" => match (v, r) {
                    (Valor::Cadena(s), Valor::Numero(n)) => {
                        let l = s.chars().count() as f64;
                        if regla == "minLength" {
                            l >= *n
                        } else {
                            l <= *n
                        }
                    }
                    _ => true,
                },
                "required" => {
                    (r.lista().iter()).all(|c| c.texto().is_some_and(|c| v.campo(c).is_some()))
                }
                "additionalProperties" => match (v, r) {
                    (Valor::Objeto(c), Valor::Logico(false)) => c.iter().all(|(k, _)| {
                        esquema
                            .campo("properties")
                            .is_some_and(|p| p.campo(k).is_some())
                    }),
                    (_, Valor::Logico(_)) => true,
                    _ => false,
                },
                "properties" => {
                    if let Valor::Objeto(p) = r {
                        for (k, e) in p {
                            if let Some(c) = v.campo(k) {
                                validar(c, e).map_err(|m| format!("{k}: {m}"))?;
                            }
                        }
                    }
                    true
                }
                "items" => {
                    for e in v.lista() {
                        validar(e, r)?;
                    }
                    true
                }
                otra => return Err(format!("regla de esquema desconocida: {otra}")),
            };
            if !bien {
                return Err(format!("no cumple {regla}: {v:?}"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ida_y_vuelta_de_cadenas() {
        for t in ["", "a\"b\\c\nd\te\u{1}\u{7f}", "ñandú \u{1F600}"] {
            assert_eq!(leer(&cadena(t)).unwrap(), Valor::Cadena(t.into()));
        }
        assert_eq!(numero(f64::NEG_INFINITY), "null");
        assert_eq!(leer(&numero(6.25)).unwrap(), Valor::Numero(6.25));
    }

    #[test]
    fn el_anidamiento_tiene_tope() {
        for t in ["[", "{\"a\":"] {
            assert!(leer(&t.repeat(2_000_000)).is_err());
        }
        assert!(leer(&format!("{}{}", "[".repeat(100), "]".repeat(100))).is_ok());
    }

    /// Ninguna regla rara del esquema ni valor de otro tipo entra en pánico.
    #[test]
    fn validar_no_entra_en_panico() {
        for e in [
            "{}",
            "[]",
            "1",
            "{\"type\":5}",
            "{\"required\":[1]}",
            "{\"properties\":[]}",
            "{\"$ref\":\"#\"}",
            "{\"items\":{\"$ref\":\"#/x\"}}",
            "{\"enum\":{}}",
        ] {
            let e = leer(e).unwrap();
            for v in ["null", "[1,2]", "{\"a\":1}", "\"x\""] {
                let _ = validar(&leer(v).unwrap(), &e);
            }
        }
    }

    #[test]
    fn rechaza_json_roto() {
        for t in ["", "{", "[1,]", "{\"a\":1,\"a\":2}", "1 2", "\"a", "{a:1}"] {
            assert!(leer(t).is_err(), "{t}");
        }
    }
}
