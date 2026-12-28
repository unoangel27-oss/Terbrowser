use crate::{parsear_rango, Rango};

/// Unidades soportadas (las que usa HTML/CSS).
#[derive(Debug, Clone, PartialEq)]
pub enum Unidad {
    Px,
    Em,
    Rem,
    Porcentaje, // %
    Vw,
    Vh,
    Vmin,
    Vmax,
    Ch,
    Ex,
    Cm,
    Mm,
    In,
    Pt,
    Pc,
    Q,
    Deg,
    Rad,
    Turn,
    S,
    Ms,
    Fr,
    Ninguna, // sin unidad (ej. opacity, z-index)
}

impl Unidad {
    pub fn desde_texto(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "px" => Unidad::Px,
            "em" => Unidad::Em,
            "rem" => Unidad::Rem,
            "%" => Unidad::Porcentaje,
            "vw" => Unidad::Vw,
            "vh" => Unidad::Vh,
            "vmin" => Unidad::Vmin,
            "vmax" => Unidad::Vmax,
            "ch" => Unidad::Ch,
            "ex" => Unidad::Ex,
            "cm" => Unidad::Cm,
            "mm" => Unidad::Mm,
            "in" => Unidad::In,
            "pt" => Unidad::Pt,
            "pc" => Unidad::Pc,
            "q" => Unidad::Q,
            "deg" => Unidad::Deg,
            "rad" => Unidad::Rad,
            "turn" => Unidad::Turn,
            "s" => Unidad::S,
            "ms" => Unidad::Ms,
            "fr" => Unidad::Fr,
            "" => Unidad::Ninguna,
            _ => Unidad::Ninguna,
        }
    }

    pub fn como_texto(&self) -> &'static str {
        match self {
            Unidad::Px => "px",
            Unidad::Em => "em",
            Unidad::Rem => "rem",
            Unidad::Porcentaje => "%",
            Unidad::Vw => "vw",
            Unidad::Vh => "vh",
            Unidad::Vmin => "vmin",
            Unidad::Vmax => "vmax",
            Unidad::Ch => "ch",
            Unidad::Ex => "ex",
            Unidad::Cm => "cm",
            Unidad::Mm => "mm",
            Unidad::In => "in",
            Unidad::Pt => "pt",
            Unidad::Pc => "pc",
            Unidad::Q => "q",
            Unidad::Deg => "deg",
            Unidad::Rad => "rad",
            Unidad::Turn => "turn",
            Unidad::S => "s",
            Unidad::Ms => "ms",
            Unidad::Fr => "fr",
            Unidad::Ninguna => "",
        }
    }
}

/// Valor numerico con unidad.
#[derive(Debug, Clone, PartialEq)]
pub struct Valor {
    pub numero: f64,
    pub unidad: Unidad,
}

impl Valor {
    pub fn new(numero: f64, unidad: Unidad) -> Self {
        Self { numero, unidad }
    }

    /// Parsea "240px", "50%", "1.5em", "0.5", "180deg", "-10px", "calc(100px - 20px)" (aprox).
    pub fn parsear(texto: &str) -> Result<Self, String> {
        let t = texto.trim();
        if t.is_empty() {
            return Err("valor vacio".into());
        }
        // Soporte basico de calc(): evalua solo sumas/restas de numeros con misma unidad.
        let t = if t.to_lowercase().starts_with("calc(") && t.ends_with(')') {
            evaluar_calc(&t[5..t.len() - 1])?
        } else {
            t.to_string()
        };
        let chars: Vec<char> = t.chars().collect();
        let mut i = 0;
        // signo opcional
        if i < chars.len() && (chars[i] == '-' || chars[i] == '+') {
            i += 1;
        }
        let mut visto_digito = false;
        while i < chars.len() {
            let c = chars[i];
            if c.is_ascii_digit() || c == '.' || c == 'e' || c == 'E' {
                // manejo simple de exponente
                if c == 'e' || c == 'E' {
                    i += 1;
                    if i < chars.len() && (chars[i] == '-' || chars[i] == '+') {
                        i += 1;
                    }
                    continue;
                }
                visto_digito = true;
                i += 1;
            } else {
                break;
            }
        }
        let num_end = i;
        if !visto_digito {
            return Err(format!("no se encontro numero en '{}'", t));
        }
        let num_str: String = chars[..num_end].iter().collect();
        let unidad_str: String = chars[num_end..].iter().collect();
        let unidad_trim = unidad_str.trim();
        // Rechazar cualquier texto extra o unidad no reconocida.
        let unidad = Unidad::desde_texto(unidad_trim);
        if !unidad_trim.is_empty() && unidad == Unidad::Ninguna {
            return Err(format!("unidad desconocida o texto extra: '{}'", unidad_trim));
        }
        let numero: f64 = num_str
            .parse()
            .map_err(|_| format!("numero invalido: '{}'", num_str))?;
        Ok(Valor { numero, unidad })
    }

    pub fn a_texto(&self) -> String {
        if (self.numero - self.numero.round()).abs() < 0.0001 {
            format!("{}{}", self.numero.round() as i64, self.unidad.como_texto())
        } else {
            // evitar trailing zeros feos
            let s = format!("{}", self.numero);
            format!("{}{}", s, self.unidad.como_texto())
        }
    }
}

fn evaluar_calc(expr: &str) -> Result<String, String> {
    // Soporta sumas y restas encadenadas con la misma unidad: "100px - 20px + 5px".
    let expr = expr.trim();
    if expr.is_empty() {
        return Err("calc() vacio".into());
    }
    // Separa terminos por '+'/'-' que no sean signo inicial de un numero.
    let mut terminos: Vec<(char, &str)> = Vec::new();
    let mut inicio = 0;
    let mut signo = '+';
    for (idx, c) in expr.char_indices() {
        if (c == '+' || c == '-') && idx > inicio && !expr[inicio..idx].trim().is_empty() {
            terminos.push((signo, expr[inicio..idx].trim()));
            signo = c;
            inicio = idx + c.len_utf8();
        }
    }
    terminos.push((signo, expr[inicio..].trim()));

    let mut total = 0.0;
    let mut unidad = None;
    for (signo, termino) in terminos {
        let v = Valor::parsear(termino)?;
        match &unidad {
            None => unidad = Some(v.unidad),
            Some(u) if *u != v.unidad => return Err("unidades distintas en calc()".into()),
            _ => {}
        }
        total += match signo {
            '+' => v.numero,
            '-' => -v.numero,
            _ => return Err("operador no soportado".into()),
        };
    }
    let unidad = unidad.unwrap_or(Unidad::Ninguna);
    Ok(format!("{}{}", total, unidad.como_texto()))
}

/// Propiedad con nombre valido CSS/HTML y rango [min | max].
#[derive(Debug, Clone)]
pub struct Propiedad {
    pub nombre: String,
    pub rango: Rango,
    pub unidad: Unidad,
}

impl Propiedad {
    /// Crea una propiedad. El nombre debe ser un identificador valido (letras, numeros, -, _).
    pub fn new(nombre: &str, min: f64, max: f64, unidad: Unidad) -> Result<Self, String> {
        if !es_identificador_valido(nombre) {
            return Err(format!(
                "nombre invalido '{}': use letras, numeros, '-' o '_'",
                nombre
            ));
        }
        Ok(Self {
            nombre: nombre.to_string(),
            rango: Rango::new(min, max),
            unidad,
        })
    }

    /// Crea desde la sintaxis [min: X | max: Y].
    pub fn desde_declaracion(nombre: &str, declaracion: &str) -> Result<Self, String> {
        let (min_s, max_s) = parsear_rango(declaracion)?;
        let min_v = Valor::parsear(&min_s)?;
        let max_v = Valor::parsear(&max_s)?;
        let unidad = if min_v.unidad == Unidad::Ninguna {
            max_v.unidad.clone()
        } else {
            min_v.unidad.clone()
        };
        Self::new(nombre, min_v.numero, max_v.numero, unidad)
    }

    /// Calcula el valor a partir de un porcentaje (0.0 a 1.0).
    pub fn calcular(&self, porcentaje: f64) -> Valor {
        Valor::new(self.rango.valor(porcentaje), self.unidad.clone())
    }

    /// Devuelve el porcentaje de un valor dentro del rango.
    pub fn porcentaje(&self, valor: f64) -> f64 {
        self.rango.porcentaje(valor)
    }

    /// Limita un valor al rango y lo devuelve con unidad.
    pub fn limitar(&self, valor: f64) -> Valor {
        Valor::new(self.rango.limitar(valor), self.unidad.clone())
    }
}

/// Valida identificador estilo CSS/HTML (simple y seguro).
pub fn es_identificador_valido(nombre: &str) -> bool {
    if nombre.is_empty() {
        return false;
    }
    let mut chars = nombre.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' || c == '-' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsea_valor() {
        let v = Valor::parsear("240px").unwrap();
        assert_eq!(v.numero, 240.0);
        assert_eq!(v.unidad, Unidad::Px);
    }

    #[test]
    fn parsea_negativo() {
        let v = Valor::parsear("-10px").unwrap();
        assert_eq!(v.numero, -10.0);
    }

    #[test]
    fn parsea_calc() {
        let v = Valor::parsear("calc(100px - 20px)").unwrap();
        assert_eq!(v.numero, 80.0);
        assert_eq!(v.unidad, Unidad::Px);
    }

    #[test]
    fn propiedad_desde_declaracion() {
        let p = Propiedad::desde_declaracion("font-size", "[min: 1px | max: 300px]").unwrap();
        let v = p.calcular(0.8);
        assert!((v.numero - 240.2).abs() < 0.1);
        assert_eq!(v.unidad, Unidad::Px);
    }

    #[test]
    fn identificador_valido() {
        assert!(es_identificador_valido("font-size"));
        assert!(es_identificador_valido("pos_x"));
        assert!(!es_identificador_valido("1px"));
        assert!(es_identificador_valido("_privado"));
        assert!(!es_identificador_valido(""));
        assert!(!es_identificador_valido("font size"));
    }

    #[test]
    fn unidades_roundtrip() {
        for u in [
            Unidad::Px, Unidad::Em, Unidad::Rem, Unidad::Porcentaje, Unidad::Vw, Unidad::Vh,
            Unidad::Vmin, Unidad::Vmax, Unidad::Ch, Unidad::Ex, Unidad::Cm, Unidad::Mm,
            Unidad::In, Unidad::Pt, Unidad::Pc, Unidad::Q, Unidad::Deg, Unidad::Rad,
            Unidad::Turn, Unidad::S, Unidad::Ms, Unidad::Fr, Unidad::Ninguna,
        ] {
            assert_eq!(Unidad::desde_texto(u.como_texto()), u);
        }
    }

    #[test]
    fn calc_encadenado_y_negativos() {
        let v = Valor::parsear("calc(100px - 20px + 5px)").unwrap();
        assert_eq!(v.numero, 85.0);
        assert_eq!(v.unidad, Unidad::Px);
        let v = Valor::parsear("calc(-10px + 20px)").unwrap();
        assert_eq!(v.numero, 10.0);
        let v = Valor::parsear("calc(10px - -5px)").unwrap();
        assert_eq!(v.numero, 15.0);
    }

    #[test]
    fn calc_rechaza_unidades_distintas_y_vacio() {
        assert!(Valor::parsear("calc(100px - 20em)").is_err());
        assert!(Valor::parsear("calc()").is_err());
    }

    #[test]
    fn valores_invalidos_fallan() {
        assert!(Valor::parsear("").is_err());
        assert!(Valor::parsear("abc").is_err());
        assert!(Valor::parsear("4px 12px").is_err());
        assert!(Valor::parsear("12zzz").is_err());
    }

    #[test]
    fn propiedad_limitar_y_declaracion_mixta() {
        let p = Propiedad::desde_declaracion("opacity", "[min: 0 | max: 1]").unwrap();
        assert_eq!(p.limitar(-0.2).numero, 0.0);
        assert_eq!(p.limitar(2.5).numero, 1.0);
        assert_eq!(p.calcular(0.25).numero, 0.25);
        let q = Propiedad::desde_declaracion("font-size", "[min: 0 | max: 300px]").unwrap();
        assert_eq!(q.unidad, Unidad::Px);
        assert_eq!(q.calcular(1.0).a_texto(), "300px");
    }
}
