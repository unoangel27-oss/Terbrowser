//! CSS: parseo con cssparser de reglas, selectores y declaraciones.
//!
//! Trabaja sobre hojas `<style>` y atributos `style=""`. Guarda los selectores
//! ya validados con `selectors` y los valores en un AST sencillo (`ValorCss`).

use cssparser::color::{parse_hash_color, parse_named_color};
use cssparser::{
    AtRuleParser, DeclarationParser, ParseError, Parser as CssParser, ParserState,
    QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser, StyleSheetParser, ToCss, Token,
};
use markup5ever_rcdom::Handle;
use rango::Color;

use crate::dom;
use crate::selector::{ListaSelector, MotorParser};
use selectors::parser::{ParseRelative, SelectorList};

type ErrCss = ParseError<()>;

fn error_token<T>() -> Result<T, ErrCss> {
    Err(ParseError::unexpected_token())
}

/// Unidad de una medida CSS antes de resolver a pixeles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnidadLargo {
    Px,
    Em,
    Rem,
    Pct,
    Vw,
    Vh,
    Pt,
    Pc,
    In,
    Cm,
    Mm,
}

/// Medida CSS: numero + unidad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Largo {
    pub valor: f32,
    pub unidad: UnidadLargo,
}

impl Largo {
    pub fn px(v: f32) -> Self {
        Self { valor: v, unidad: UnidadLargo::Px }
    }
    pub fn cero() -> Self {
        Self::px(0.0)
    }
}

/// Valor ya tokenizado de una declaracion CSS.
#[derive(Debug, Clone, PartialEq)]
pub enum ValorCss {
    Largo(Largo),
    Color(Color),
    Ident(String),
    Cadena(String),
    Numero(f32),
    Lista(Vec<ValorCss>),
}

impl ValorCss {
    /// Primer valor de la lista (o el mismo si no es lista).
    pub fn primero(&self) -> &ValorCss {
        match self {
            ValorCss::Lista(v) => v.first().unwrap_or(self),
            otro => otro,
        }
    }
    pub fn como_largo(&self) -> Option<Largo> {
        match self.primero() {
            ValorCss::Largo(l) => Some(*l),
            ValorCss::Numero(n) => Some(Largo { valor: *n, unidad: UnidadLargo::Px }),
            _ => None,
        }
    }
    pub fn como_color(&self) -> Option<Color> {
        match self.primero() {
            ValorCss::Color(c) => Some(*c),
            ValorCss::Ident(s) => texto_a_color(s),
            _ => None,
        }
    }
    pub fn como_ident(&self) -> Option<&str> {
        match self {
            ValorCss::Ident(s) => Some(s.as_str()),
            _ => None,
        }
    }
    pub fn como_numero(&self) -> Option<f32> {
        match self.primero() {
            ValorCss::Numero(n) => Some(*n),
            ValorCss::Largo(l) if l.unidad == UnidadLargo::Px => Some(l.valor),
            _ => None,
        }
    }
}

/// Declaracion CSS individual.
#[derive(Debug, Clone)]
pub struct Declaracion {
    pub nombre: String,
    pub valor: ValorCss,
    pub importante: bool,
}

/// Regla de estilo: selector(es) + declaraciones.
#[derive(Debug, Clone)]
pub struct Regla {
    pub selectores: ListaSelector,
    pub declaraciones: Vec<Declaracion>,
}

/// Origen de una hoja de estilos dentro de la cascada CSS.
///
/// Para declaraciones normales el orden de prioridad es
/// Agente < Usuario < Autor (hoja) < EnLinea (atributo `style`).
/// Para declaraciones `!important` el orden de origenes se invierte:
/// EnLinea/Autor < Usuario < Agente; dentro del origen autor, lo importante
/// en linea gana a lo importante de hoja por especificidad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Origen {
    Agente,
    Usuario,
    #[default]
    Autor,
    EnLinea,
}

impl Origen {
    /// Prioridad de una declaracion normal (mayor = mas prioridad).
    pub fn rango_normal(self) -> u8 {
        match self {
            Origen::Agente => 0,
            Origen::Usuario => 1,
            Origen::Autor => 2,
            Origen::EnLinea => 3,
        }
    }

    /// Prioridad de una declaracion `!important` (mayor = mas prioridad).
    /// Invierte Agente/Usuario respecto a las normales; Autor y EnLinea son
    /// ambos del autor, con lo importante en linea por encima de la hoja.
    pub fn rango_importante(self) -> u8 {
        match self {
            Origen::Autor => 0,
            Origen::EnLinea => 1,
            Origen::Usuario => 2,
            Origen::Agente => 3,
        }
    }
}

/// Hoja de estilos parseada.
#[derive(Debug, Clone, Default)]
pub struct Hoja {
    pub reglas: Vec<Regla>,
    pub origen: Origen,
}

/// Convierte un nombre de color CSS a Color.
pub fn texto_a_color(s: &str) -> Option<Color> {
    let low = s.trim().to_lowercase();
    if let Ok((r, g, b)) = parse_named_color(&low) {
        return Some(Color::new(r, g, b));
    }
    if low == "transparent" {
        return Some(Color::con_alpha(0, 0, 0, 0.0));
    }
    match rango::Color::desde_texto(&low) {
        Ok(c) => Some(c),
        Err(_) => None,
    }
}

fn unidad_de(texto: &str) -> Option<UnidadLargo> {
    Some(match texto.to_ascii_lowercase().as_str() {
        "px" => UnidadLargo::Px,
        "em" => UnidadLargo::Em,
        "rem" => UnidadLargo::Rem,
        "%" => UnidadLargo::Pct,
        "vw" => UnidadLargo::Vw,
        "vh" => UnidadLargo::Vh,
        "pt" => UnidadLargo::Pt,
        "pc" => UnidadLargo::Pc,
        "in" => UnidadLargo::In,
        "cm" => UnidadLargo::Cm,
        "mm" => UnidadLargo::Mm,
        _ => return None,
    })
}

fn hsl_a_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let h = ((h % 360.0) + 360.0) % 360.0 / 60.0;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r1, g1, b1) = match h as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn parsear_color_funcion(nombre: &str, input: &mut CssParser) -> Result<Color, ErrCss> {
    #[derive(Clone, Copy)]
    enum Arg {
        Num(f32),
        Pct(f32),
    }
    let args = input.parse_nested_block(|inp| -> Result<Vec<Arg>, ErrCss> {
        let mut out = Vec::new();
        while let Ok(tok) = inp.next_including_whitespace() {
            match tok.clone() {
                Token::WhiteSpace(_) | Token::Comma | Token::Comment(_) | Token::Delim('/') => continue,
                Token::Number { value, .. } => out.push(Arg::Num(value)),
                Token::Percentage { unit_value, .. } => out.push(Arg::Pct(unit_value)),
                Token::Ident(ref s) if s.eq_ignore_ascii_case("deg") => {}
                _ => return error_token(),
            }
        }
        Ok(out)
    })?;
    if args.len() < 3 || args.len() > 4 {
        return error_token();
    }
    let canal = |a: &Arg, max: f32| -> u8 {
        match *a {
            Arg::Num(v) => v.clamp(0.0, max).round() as u8,
            Arg::Pct(p) => (p.clamp(0.0, 1.0) * max).round() as u8,
        }
    };
    let alpha = if args.len() == 4 {
        Some(match args[3] {
            Arg::Num(v) => v.clamp(0.0, 1.0),
            Arg::Pct(p) => p.clamp(0.0, 1.0),
        })
    } else {
        None
    };
    if nombre == "rgb" || nombre == "rgba" {
        let (r, g, b) = (canal(&args[0], 255.0), canal(&args[1], 255.0), canal(&args[2], 255.0));
        Ok(match alpha {
            Some(a) => Color::con_alpha(r, g, b, a),
            None => Color::new(r, g, b),
        })
    } else {
        let h = match args[0] {
            Arg::Num(v) => v,
            Arg::Pct(p) => p * 360.0,
        };
        let sat = match args[1] {
            Arg::Num(v) => v / 100.0,
            Arg::Pct(p) => p,
        };
        let lig = match args[2] {
            Arg::Num(v) => v / 100.0,
            Arg::Pct(p) => p,
        };
        let (r, g, b) = hsl_a_rgb(h, sat.clamp(0.0, 1.0), lig.clamp(0.0, 1.0));
        Ok(match alpha {
            Some(a) => Color::con_alpha(r, g, b, a),
            None => Color::new(r, g, b),
        })
    }
}

/// `calc(A ± B)` simple: mismas unidades (o 0 + otra unidad).
fn parsear_calc(input: &mut CssParser) -> Result<ValorCss, ErrCss> {
    let mut valores: Vec<(bool, Largo)> = Vec::new();
    let mut resta = false;
    while let Ok(tok) = input.next_including_whitespace() {
        match tok.clone() {
            Token::WhiteSpace(_) | Token::Comment(_) => continue,
            Token::Delim('+') => {
                resta = false;
                continue;
            }
            Token::Delim('-') => {
                resta = true;
                continue;
            }
            Token::Number { value, .. } => valores.push((resta, Largo::px(value))),
            Token::Percentage { unit_value, .. } => {
                valores.push((resta, Largo { valor: unit_value * 100.0, unidad: UnidadLargo::Pct }))
            }
            Token::Dimension { value, ref unit, .. } => {
                let u = match unidad_de(unit) {
                    Some(u) => u,
                    None => return error_token(),
                };
                valores.push((resta, Largo { valor: value, unidad: u }));
            }
            Token::ParenthesisBlock => {
                let v = input.parse_nested_block(parsear_calc)?;
                let l = match v.como_largo() {
                    Some(l) => l,
                    None => return error_token(),
                };
                valores.push((resta, l));
            }
            _ => return error_token(),
        }
    }
    if valores.len() != 2 {
        return error_token();
    }
    let (signo, b) = valores[1];
    let (_, a) = valores[0];
    let mult = if signo { -1.0 } else { 1.0 };
    if a.unidad == b.unidad {
        return Ok(ValorCss::Largo(Largo { valor: a.valor + mult * b.valor, unidad: a.unidad }));
    }
    if a.unidad == UnidadLargo::Px && a.valor == 0.0 {
        return Ok(ValorCss::Largo(Largo { valor: mult * b.valor, unidad: b.unidad }));
    }
    if b.unidad == UnidadLargo::Px && b.valor == 0.0 {
        return Ok(ValorCss::Largo(a));
    }
    error_token()
}

/// Porcentaje que el motor usa para resolver un rango CSS sin punto de
/// interpolacion explicito: el valor intermedio (50 %).
const PORCENTAJE_RANGO_CSS: f64 = 0.5;

/// Serializa los tokens de un bloque `[ ... ]` ya abierto para pasarlos a
/// `rango::parsear_rango`. Ignora comentarios.
fn texto_de_bloque(input: &mut CssParser) -> Result<String, ErrCss> {
    let mut texto = String::new();
    while let Ok(tok) = input.next_including_whitespace() {
        match tok.clone() {
            Token::Comment(_) => continue,
            Token::Function(nombre) => {
                // `rgb(...)`, `rgba(...)`, etc.: cerrar el parentesis que el
                // tokenizador consume al entrar al bloque.
                texto.push_str(&nombre);
                texto.push('(');
                let dentro = input.parse_nested_block(texto_de_bloque)?;
                texto.push_str(dentro.trim());
                texto.push(')');
            }
            Token::ParenthesisBlock => {
                let dentro = input.parse_nested_block(texto_de_bloque)?;
                texto.push('(');
                texto.push_str(dentro.trim());
                texto.push(')');
            }
            otro => texto.push_str(&otro.to_css_string()),
        }
    }
    Ok(texto)
}

/// Parsea un valor CSS suelto (sin `!important`) y lo devuelve tal cual.
fn parsear_valor_simple(texto: &str) -> Option<ValorCss> {
    let mut parser = CssParser::new(texto);
    match parsear_valor(&mut parser) {
        Ok((v, false)) => Some(v),
        _ => None,
    }
}

fn numero_como_f64(v: &ValorCss) -> Option<(f64, Option<UnidadLargo>)> {
    match v {
        ValorCss::Numero(n) => Some((*n as f64, None)),
        ValorCss::Largo(l) => Some((l.valor as f64, Some(l.unidad))),
        _ => None,
    }
}

/// Resuelve la sintaxis Rango `[min: X | max: Y]` dentro de un valor CSS.
///
/// Acepta:
/// - longitudes con la misma unidad: `[min: 10px | max: 40px]` (tambien em, rem, %, etc.);
/// - numeros sin unidad: `[min: 0 | max: 1]` (opacidad, font-weight, line-height);
/// - colores: `[min: #000000 | max: #ffffff]`, nombres, rgb(), rgba(), hsl(), hsla().
///
/// El calculo lo hace la libreria `rango` (`parsear_rango`, `Rango::valor` y
/// `Catalogo::interpolar_color`). Sin punto de interpolacion explicito se usa
/// el 50 % del rango. Un numero suelto junto a una longitud en px se interpreta
/// como px. Cualquier mezcla de unidades incompatible es un valor invalido.
fn parsear_rango_css(texto: &str) -> Result<ValorCss, ErrCss> {
    let rodeado = format!("[{}]", texto);
    let (min_txt, max_txt) = rango::parsear_rango(&rodeado).map_err(|_| ParseError::unexpected_token())?;
    let min = parsear_valor_simple(&min_txt).ok_or_else(ParseError::unexpected_token)?;
    let max = parsear_valor_simple(&max_txt).ok_or_else(ParseError::unexpected_token)?;

    match (&min, &max) {
        (ValorCss::Color(cmin), ValorCss::Color(cmax)) => {
            // Interpolacion de color con Rango: porcentaje 0.5 entre min y max.
            let catalogo = rango::Catalogo::nuevo();
            let color = catalogo.interpolar_color(*cmin, *cmax, PORCENTAJE_RANGO_CSS);
            Ok(ValorCss::Color(color))
        }
        _ => {
            let (a, ua) = numero_como_f64(&min).ok_or_else(ParseError::unexpected_token)?;
            let (b, ub) = numero_como_f64(&max).ok_or_else(ParseError::unexpected_token)?;
            let unidad = match (ua, ub) {
                (Some(u1), Some(u2)) if u1 == u2 => Some(u1),
                (Some(UnidadLargo::Px), None) | (None, Some(UnidadLargo::Px)) => Some(UnidadLargo::Px),
                (None, None) => None,
                _ => return error_token(),
            };
            let r = rango::Rango::new(a, b);
            let valor = r.valor(PORCENTAJE_RANGO_CSS) as f32;
            Ok(match unidad {
                Some(u) => ValorCss::Largo(Largo { valor, unidad: u }),
                None => ValorCss::Numero(valor),
            })
        }
    }
}

/// Convierte los tokens de un valor CSS en `ValorCss`. Devuelve (valor, importante).
fn parsear_valor(input: &mut CssParser) -> Result<(ValorCss, bool), ErrCss> {
    let mut items: Vec<ValorCss> = Vec::new();
    let mut importante = false;
    loop {
        let tok = match input.next_including_whitespace() {
            Ok(t) => t.clone(),
            Err(_) => break,
        };
        match tok {
            Token::WhiteSpace(_) | Token::Comment(_) => continue,
            Token::Comma => continue,
            Token::Delim('!') => {
                importante = true;
                continue;
            }
            Token::Ident(s) if importante && s.eq_ignore_ascii_case("important") => continue,
            Token::Delim('/') => items.push(ValorCss::Ident("/".into())),
            Token::Ident(s) => {
                if let Some(c) = texto_a_color(&s) {
                    items.push(ValorCss::Color(c));
                } else {
                    items.push(ValorCss::Ident(s.to_string()));
                }
            }
            Token::Hash(s) | Token::IDHash(s) => {
                let c = match parse_hash_color(s.as_bytes()) {
                    Ok((r, g, b, a)) => Color::con_alpha(r, g, b, a),
                    Err(_) => match rango::Color::desde_hex(&format!("#{}", s)) {
                        Ok(c) => c,
                        Err(_) => return error_token(),
                    },
                };
                items.push(ValorCss::Color(c));
            }
            Token::Number { value, .. } => items.push(ValorCss::Numero(value)),
            Token::Percentage { unit_value, .. } => items.push(ValorCss::Largo(Largo {
                valor: unit_value * 100.0,
                unidad: UnidadLargo::Pct,
            })),
            Token::Dimension { value, ref unit, .. } => {
                if let Some(u) = unidad_de(unit) {
                    items.push(ValorCss::Largo(Largo { valor: value, unidad: u }));
                } else if unit.eq_ignore_ascii_case("deg") {
                    items.push(ValorCss::Numero(value));
                } else {
                    items.push(ValorCss::Ident(format!("{}{}", value, unit)));
                }
            }
            Token::QuotedString(s) => items.push(ValorCss::Cadena(s.to_string())),
            Token::Function(ref name) => {
                let bajo = name.to_ascii_lowercase();
                match bajo.as_str() {
                    "rgb" | "rgba" | "hsl" | "hsla" => {
                        let c = parsear_color_funcion(&bajo, input)?;
                        items.push(ValorCss::Color(c));
                    }
                    "calc" => {
                        let v = input.parse_nested_block(parsear_calc)?;
                        items.push(v);
                    }
                    _ => {
                        let _ = input.parse_nested_block(|_| -> Result<(), ErrCss> { Ok(()) });
                        return error_token();
                    }
                }
            }
            Token::SquareBracketBlock => {
                // Rango de Rango: `[min: X | max: Y]`.
                let contenido = input.parse_nested_block(texto_de_bloque)?;
                let v = parsear_rango_css(&contenido)?;
                items.push(v);
            }
            Token::ParenthesisBlock | Token::CurlyBracketBlock => {
                let _ = input.parse_nested_block(|_| -> Result<(), ErrCss> { Ok(()) });
                return error_token();
            }
            _ => return error_token(),
        }
    }
    if items.is_empty() {
        return error_token();
    }
    let valor = if items.len() == 1 { items.pop().unwrap() } else { ValorCss::Lista(items) };
    Ok((valor, importante))
}

fn parse_declaracion<'i>(
    name: cssparser::CowRcStr<'i>,
    input: &mut CssParser<'i>,
) -> Result<Declaracion, ErrCss> {
    let (valor, importante) = parsear_valor(input)?;
    Ok(Declaracion { nombre: name.to_ascii_lowercase(), valor, importante })
}

/// Parser de valores de declaraciones (para bloques y atributos style).
struct ParserDecl;

impl<'i> DeclarationParser<'i> for ParserDecl {
    type Declaration = Declaracion;
    type Error = ();
    fn parse_value(
        &mut self,
        name: cssparser::CowRcStr<'i>,
        input: &mut CssParser<'i>,
        _start: &ParserState,
    ) -> Result<Declaracion, ErrCss> {
        parse_declaracion(name, input)
    }
}

impl<'i> QualifiedRuleParser<'i> for ParserDecl {
    type Prelude = ();
    type QualifiedRule = Declaracion;
    type Error = ();
}

impl<'i> AtRuleParser<'i> for ParserDecl {
    type Prelude = ();
    type AtRule = Declaracion;
    type Error = ();
}

impl<'i> RuleBodyItemParser<'i, Declaracion, ()> for ParserDecl {
    fn parse_declarations(&self) -> bool {
        true
    }
    fn parse_qualified(&self) -> bool {
        false
    }
}

/// Parsea una hoja de estilos CSS completa y le asigna un origen en la cascada.
pub fn parsear_hoja_de(css: &str, origen: Origen) -> Hoja {
    let mut hoja = parsear_hoja(css);
    hoja.origen = origen;
    hoja
}

/// Parsea una hoja de estilos CSS completa (origen autor por defecto).
pub fn parsear_hoja(css: &str) -> Hoja {
    struct ParserHoja;

    impl<'i> AtRuleParser<'i> for ParserHoja {
        type Prelude = ();
        type AtRule = Regla;
        type Error = ();
    }

    impl<'i> QualifiedRuleParser<'i> for ParserHoja {
        type Prelude = ListaSelector;
        type QualifiedRule = Regla;
        type Error = ();

        fn parse_prelude(
            &mut self,
            input: &mut CssParser<'i>,
        ) -> Result<Self::Prelude, ErrCss> {
            SelectorList::parse(&MotorParser, input, ParseRelative::No)
                .map_err(|_| ParseError::unexpected_token())
        }

        fn parse_block(
            &mut self,
            prelude: Self::Prelude,
            _start: &ParserState,
            input: &mut CssParser<'i>,
        ) -> Result<Self::QualifiedRule, ErrCss> {
            // `input` ya es el parser del contenido del bloque `{ ... }`.
            let mut parser = ParserDecl;
            let mut declaraciones = Vec::new();
            {
                let mut body = RuleBodyParser::new(input, &mut parser);
                for item in body.by_ref() {
                    if let Ok(d) = item {
                        declaraciones.push(d);
                    }
                }
            }
            Ok(Regla { selectores: prelude, declaraciones })
        }
    }

    let mut parser = CssParser::new(css);
    let mut parser_hoja = ParserHoja;
    let mut hoja = Hoja::default();
    {
        let mut iter = StyleSheetParser::new(&mut parser, &mut parser_hoja);
        for regla in iter.by_ref() {
            if let Ok(r) = regla {
                if !r.declaraciones.is_empty() {
                    hoja.reglas.push(r);
                }
            }
        }
    }
    hoja
}

/// Parsea el contenido de un atributo `style=""`.
pub fn parsear_estilo_inline(texto: &str) -> Vec<Declaracion> {
    let mut parser = CssParser::new(texto);
    let mut parser_decl = ParserDecl;
    let mut out = Vec::new();
    {
        let mut body = RuleBodyParser::new(&mut parser, &mut parser_decl);
        for item in body.by_ref() {
            if let Ok(d) = item {
                out.push(d);
            }
        }
    }
    out
}

/// Recolecta todas las hojas `<style>` del documento en orden de aparicion.
pub fn hojas_del_documento(doc: &Handle) -> Vec<Hoja> {
    let mut estilo_texto = Vec::new();
    dom::recorrer_elementos(doc, &mut |h| {
        if dom::nombre(h).as_deref() == Some("style") {
            let contenido = dom::texto_plano(h);
            if !contenido.trim().is_empty() {
                estilo_texto.push(contenido);
            }
        }
    });
    estilo_texto.iter().map(|t| parsear_hoja(t)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regla_simple() {
        let hoja = parsear_hoja("h1 { color: #111111; font-size: 48px; margin: 0 0 24px 0; }");
        assert_eq!(hoja.reglas.len(), 1);
        let r = &hoja.reglas[0];
        assert_eq!(r.declaraciones.len(), 3);
        assert_eq!(r.declaraciones[0].nombre, "color");
        assert_eq!(r.declaraciones[0].valor.como_color(), Some(Color::desde_hex("#111111").unwrap()));
        assert_eq!(r.declaraciones[1].valor.como_largo(), Some(Largo::px(48.0)));
        match &r.declaraciones[2].valor {
            ValorCss::Lista(v) => assert_eq!(v.len(), 4),
            _ => panic!("margin deberia ser lista"),
        }
    }

    #[test]
    fn varios_selectores() {
        let hoja = parsear_hoja("h1, .caja > p, #x { color: red }");
        assert_eq!(hoja.reglas.len(), 1);
        assert_eq!(hoja.reglas[0].selectores.slice().len(), 3);
    }

    #[test]
    fn porcentajes_y_em() {
        let hoja = parsear_hoja("p { width: 50%; height: 2em; padding: 12px 1rem }");
        let d = &hoja.reglas[0].declaraciones;
        assert_eq!(d[0].valor.como_largo().unwrap().unidad, UnidadLargo::Pct);
        assert_eq!(d[1].valor.como_largo().unwrap().unidad, UnidadLargo::Em);
        if let ValorCss::Lista(v) = &d[2].valor {
            assert_eq!(v[1].como_largo().unwrap().unidad, UnidadLargo::Rem);
        } else {
            panic!("padding lista");
        }
    }

    #[test]
    fn important_y_colores() {
        let hoja = parsear_hoja("p { color: rgb(45, 108, 181) !important; background: hsla(0, 0%, 100%, 1); }");
        let d = &hoja.reglas[0].declaraciones;
        assert!(d[0].importante);
        assert_eq!(d[0].valor.como_color(), Some(Color::new(45, 108, 181)));
        assert_eq!(d[1].valor.como_color(), Some(Color::new(255, 255, 255)));
    }

    #[test]
    fn hoja_con_regla_invalida() {
        let hoja = parsear_hoja("@media print { p { color: red } } h1 { color: blue } p { width: ; height: 10px }");
        let mut azules = 0;
        for r in &hoja.reglas {
            for d in &r.declaraciones {
                if d.nombre == "color" && d.valor.como_color() == Some(Color::new(0, 0, 255)) {
                    azules += 1;
                }
            }
        }
        assert_eq!(azules, 1);
        assert!(hoja.reglas.iter().any(|r| r.declaraciones.iter().any(|d| d.nombre == "height")));
    }

    #[test]
    fn inline_ok() {
        let d = parsear_estilo_inline("color: white; padding: 4px 8px");
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].valor.como_color(), Some(Color::new(255, 255, 255)));
    }

    #[test]
    fn comentarios_y_calc() {
        let hoja = parsear_hoja("/* comentario */ div { width: calc(100px - 20px); }");
        assert_eq!(hoja.reglas.len(), 1);
        assert_eq!(hoja.reglas[0].declaraciones[0].valor.como_largo(), Some(Largo::px(80.0)));
    }

    #[test]
    fn rango_en_longitudes_numeros_y_colores() {
        let hoja = parsear_hoja(
            "p { width: [min: 10px | max: 40px]; color: [min: #000000 | max: #ffffff]; opacity: [min: 0 | max: 1]; padding: 12px [min: 20px | max: 60px] }",
        );
        assert_eq!(hoja.reglas.len(), 1);
        let d = &hoja.reglas[0].declaraciones;
        // Rango::valor(0.5) = 25 px.
        assert_eq!(d[0].valor.como_largo(), Some(Largo::px(25.0)));
        // Catalogo::interpolar_color(#000000, #ffffff, 0.5) = #7f7f7f.
        assert_eq!(d[1].valor.como_color(), Some(Color::desde_hex("#7f7f7f").unwrap()));
        // Rango numerico: 0.5.
        assert_eq!(d[2].valor.como_numero(), Some(0.5));
        // Rango dentro de una lista de cuatro lados.
        match &d[3].valor {
            ValorCss::Lista(v) => {
                assert_eq!(v.len(), 2);
                assert_eq!(v[1].como_largo(), Some(Largo::px(40.0)));
            }
            _ => panic!("padding deberia ser lista"),
        }
    }

    #[test]
    fn rango_acepta_porcentajes_orden_invertido_y_colores_rgb() {
        let hoja = parsear_hoja(
            "p { width: [min: 10% | max: 40%]; height: [ max: 80px | min: 20px ]; background-color: [min: rgb(255, 0, 0) | max: blue]; border-width: [min: 1px | max: 5] }",
        );
        let d = &hoja.reglas[0].declaraciones;
        assert_eq!(d[0].valor.como_largo(), Some(Largo { valor: 25.0, unidad: UnidadLargo::Pct }));
        assert_eq!(d[1].valor.como_largo(), Some(Largo::px(50.0)));
        assert_eq!(d[2].valor.como_color(), Some(Color::interpolar(Color::new(255, 0, 0), Color::new(0, 0, 255), 0.5)));
        // Un numero suelto junto a una longitud en px se toma como px.
        assert_eq!(d[3].valor.como_largo(), Some(Largo::px(3.0)));
    }

    #[test]
    fn rango_invalido_descarta_la_declaracion() {
        let hoja = parsear_hoja(
            "p { width: [min: 10px | max: 2em]; color: [10px | 20px]; font-size: [min: 10px]; height: 30px }",
        );
        let d = &hoja.reglas[0].declaraciones;
        assert_eq!(d.len(), 1, "solo height deberia sobrevivir: {:?}", d);
        assert_eq!(d[0].nombre, "height");
    }

    #[test]
    fn rango_con_important_y_en_inline() {
        let hoja = parsear_hoja("p { width: [min: 10px | max: 40px] !important; }");
        let d = &hoja.reglas[0].declaraciones;
        assert!(d[0].importante);
        assert_eq!(d[0].valor.como_largo(), Some(Largo::px(25.0)));

        let inline = parsear_estilo_inline("color: [min: #000000 | max: #ffffff]; width: [min: 10px | max: 40px] !important");
        assert_eq!(inline.len(), 2);
        assert_eq!(inline[0].valor.como_color(), Some(Color::new(127, 127, 127)));
        assert!(inline[1].importante);
        assert_eq!(inline[1].valor.como_largo(), Some(Largo::px(25.0)));
    }

    #[test]
    fn rango_como_funcion_css_es_invalido() {
        // El calculo de un rango es del motor, no una funcion CSS arbitraria.
        let hoja = parsear_hoja("p { width: calc(10px + 5px); height: foo(10px) }");
        assert_eq!(hoja.reglas[0].declaraciones.len(), 1);
        assert_eq!(hoja.reglas[0].declaraciones[0].nombre, "width");
    }

    #[test]
    fn origen_por_defecto_es_autor_y_prioridades() {
        let hoja = parsear_hoja("p { color: red }");
        assert_eq!(hoja.origen, Origen::Autor);
        assert_eq!(parsear_hoja_de("p { color: red }", Origen::Usuario).origen, Origen::Usuario);
        // Normales: Agente < Usuario < Autor < EnLinea.
        assert!(Origen::Agente.rango_normal() < Origen::Usuario.rango_normal());
        assert!(Origen::Usuario.rango_normal() < Origen::Autor.rango_normal());
        assert!(Origen::Autor.rango_normal() < Origen::EnLinea.rango_normal());
        // Importantes: Agente > Usuario > EnLinea > Autor.
        assert!(Origen::Agente.rango_importante() > Origen::Usuario.rango_importante());
        assert!(Origen::Usuario.rango_importante() > Origen::EnLinea.rango_importante());
        assert!(Origen::EnLinea.rango_importante() > Origen::Autor.rango_importante());
    }
}

