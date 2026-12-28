//! Estilos calculados: cascada (hojas + inline + UA), herencia y unidades.
//!
//! Colores con `rango::Color`; tamano de fuente encuadrado con `rango::Catalogo`.
//! Las medidas con unidad porcentual se dejan en `Largo` hasta el layout, que es
//! quien conoce el ancho del bloque contenedor.

use markup5ever_rcdom::{Handle, NodeData};
use rango::{Catalogo, Color, PropiedadCalculada};
use std::collections::HashMap;

use crate::css::{
    hojas_del_documento, parsear_estilo_inline, parsear_hoja_de, Declaracion, Hoja, Largo, Origen,
    UnidadLargo, ValorCss,
};
use crate::dom;
use crate::selector::{especificidad_coincidente, Elem};

/// Dimension CSS: auto o un largo (px, %...).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Dimension {
    Auto,
    Largo(Largo),
}

impl Dimension {
    pub fn px(v: f32) -> Self {
        Dimension::Largo(Largo::px(v))
    }
    pub fn algun_largo(&self) -> Option<Largo> {
        match self {
            Dimension::Auto => None,
            Dimension::Largo(l) => Some(*l),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Block,
    Inline,
    InlineBlock,
    ListItem,
    None,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FamiliaFuente {
    Sans,
    Serif,
    Mono,
    Nombre(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alineacion {
    Izquierda,
    Centro,
    Derecha,
    Justificar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstiloBorde {
    None,
    Solid,
    Dashed,
    Dotted,
    Double,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EspacioBlanco {
    Normal,
    Nowrap,
    Pre,
    PreWrap,
    PreLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxSizing {
    ContentBox,
    BorderBox,
}

/// Estilo ya calculado para un elemento.
#[derive(Debug, Clone, PartialEq)]
pub struct Estilo {
    pub display: Display,
    pub color: Color,
    pub fondo: Option<Color>,
    pub font_size: f32,
    pub font_family: FamiliaFuente,
    pub font_weight: u16,
    pub font_italic: bool,
    pub text_align: Alineacion,
    pub line_height: Option<f32>,
    pub width: Dimension,
    pub height: Dimension,
    pub min_width: Dimension,
    pub max_width: Dimension,
    pub min_height: Dimension,
    pub max_height: Dimension,
    pub margin: [Dimension; 4], // top, right, bottom, left
    pub padding: [Largo; 4],   // top, right, bottom, left
    pub border_width: [f32; 4],
    pub border_style: [EstiloBorde; 4],
    pub border_color: [Color; 4],
    pub border_radius: [f32; 4],
    pub white_space: EspacioBlanco,
    pub subrayado: bool,
    pub tachado: bool,
    pub box_sizing: BoxSizing,
    pub opacidad: f32,
}

impl Estilo {
    pub fn negro() -> Color {
        Color::con_alpha(0, 0, 0, 1.0)
    }

    /// Estilo inicial para el elemento raiz (sin padre).
    pub fn raiz() -> Self {
        Self {
            display: Display::Block,
            color: Self::negro(),
            fondo: None,
            font_size: 16.0,
            font_family: FamiliaFuente::Sans,
            font_weight: 400,
            font_italic: false,
            text_align: Alineacion::Izquierda,
            line_height: None,
            width: Dimension::Auto,
            height: Dimension::Auto,
            min_width: Dimension::Largo(Largo::px(0.0)),
            max_width: Dimension::Auto,
            min_height: Dimension::Largo(Largo::px(0.0)),
            max_height: Dimension::Auto,
            margin: [Dimension::px(0.0); 4],
            padding: [Largo::cero(); 4],
            border_width: [0.0; 4],
            border_style: [EstiloBorde::None; 4],
            border_color: [Self::negro(); 4],
            border_radius: [0.0; 4],
            white_space: EspacioBlanco::Normal,
            subrayado: false,
            tachado: false,
            box_sizing: BoxSizing::ContentBox,
            opacidad: 1.0,
        }
    }

    /// Hereda del padre las propiedades heredables y reinicia el resto.
    pub fn heredado(padre: &Estilo) -> Self {
        let mut e = Estilo::raiz();
        e.color = padre.color;
        e.font_size = padre.font_size;
        e.font_family = padre.font_family.clone();
        e.font_weight = padre.font_weight;
        e.font_italic = padre.font_italic;
        e.text_align = padre.text_align;
        e.line_height = padre.line_height;
        e.white_space = padre.white_space;
        e.subrayado = padre.subrayado;
        e.tachado = padre.tachado;
        e
    }

    /// Valor de `font-size` que corresponde a `em` en este elemento.
    pub fn em(&self, n: f32) -> f32 {
        n * self.font_size
    }
}

/// Contexto para resolver unidades relativas.
#[derive(Debug, Clone)]
pub struct Contexto {
    pub ancho_vista: f32,
    pub alto_vista: f32,
    pub raiz_fuente: f32,
    /// Catalogo de Rango (rango [1px, 300px] para `font-size`, etc.).
    pub catalogo: Catalogo,
}

impl Contexto {
    fn nuevo(ancho_vista: f32, alto_vista: f32) -> Self {
        Self {
            ancho_vista,
            alto_vista,
            raiz_fuente: 16.0,
            catalogo: Catalogo::nuevo(),
        }
    }
}

fn largo_a_px(l: Largo, em: f32, ctx: &Contexto) -> Option<f32> {
    Some(match l.unidad {
        UnidadLargo::Px => l.valor,
        UnidadLargo::Em => l.valor * em,
        UnidadLargo::Rem => l.valor * ctx.raiz_fuente,
        UnidadLargo::Vw => l.valor * ctx.ancho_vista / 100.0,
        UnidadLargo::Vh => l.valor * ctx.alto_vista / 100.0,
        UnidadLargo::Pt => l.valor * 96.0 / 72.0,
        UnidadLargo::Pc => l.valor * 16.0,
        UnidadLargo::In => l.valor * 96.0,
        UnidadLargo::Cm => l.valor * 96.0 / 2.54,
        UnidadLargo::Mm => l.valor * 96.0 / 25.4,
        UnidadLargo::Pct => return None,
    })
}

fn resolver_largo(l: Largo, em: f32, ctx: &Contexto) -> Largo {
    if l.unidad == UnidadLargo::Pct {
        Largo { valor: l.valor, unidad: UnidadLargo::Pct }
    } else {
        Largo::px(largo_a_px(l, em, ctx).unwrap_or(0.0))
    }
}

fn resolver_dimension(d: &ValorCss, em: f32, ctx: &Contexto) -> Option<Dimension> {
    match d {
        ValorCss::Ident(s) if s.eq_ignore_ascii_case("auto") => Some(Dimension::Auto),
        ValorCss::Ident(s) if s.eq_ignore_ascii_case("none") => Some(Dimension::Auto),
        ValorCss::Ident(s) if s.eq_ignore_ascii_case("initial") => Some(Dimension::px(0.0)),
        _ => {
            let l = d.como_largo()?;
            Some(Dimension::Largo(resolver_largo(l, em, ctx)))
        }
    }
}

fn expandir_cuatro(items: &[ValorCss]) -> Option<[&ValorCss; 4]> {
    let v: [&ValorCss; 4] = match items.len() {
        1 => [&items[0], &items[0], &items[0], &items[0]],
        2 => [&items[0], &items[1], &items[0], &items[1]],
        3 => [&items[0], &items[1], &items[2], &items[1]],
        4 => [&items[0], &items[1], &items[2], &items[3]],
        _ => return None,
    };
    Some(v)
}

fn items_de(valor: &ValorCss) -> Vec<ValorCss> {
    match valor {
        ValorCss::Lista(v) => v.clone(),
        otro => vec![otro.clone()],
    }
}

/// Calcula el tamano de fuente final en px para una declaracion `font-size`.
fn calcular_font_size(valor: &ValorCss, padre_px: f32, ctx: &Contexto) -> Option<f32> {
    let l = valor.como_largo()?;
    let px = match l.unidad {
        UnidadLargo::Pct => padre_px * l.valor / 100.0,
        UnidadLargo::Em => padre_px * l.valor,
        UnidadLargo::Rem => ctx.raiz_fuente * l.valor,
        otras => largo_a_px(Largo { valor: l.valor, unidad: otras }, padre_px, ctx)?,
    };
    // Rango: la propiedad font-size del catalogo tiene rango [1px, 300px].
    let v = ctx.catalogo.calcular_desde(PropiedadCalculada::TamanoFuente, px as f64)?;
    Some(v.numero as f32)
}

fn borde_estilo_de(s: &str) -> Option<EstiloBorde> {
    Some(match s.to_ascii_lowercase().as_str() {
        "none" | "hidden" => EstiloBorde::None,
        "solid" => EstiloBorde::Solid,
        "dashed" => EstiloBorde::Dashed,
        "dotted" => EstiloBorde::Dotted,
        "double" => EstiloBorde::Double,
        _ => return None,
    })
}

fn borde_ancho_de(s: &str) -> Option<f32> {
    Some(match s.to_ascii_lowercase().as_str() {
        "thin" => 1.0,
        "medium" => 3.0,
        "thick" => 5.0,
        _ => return None,
    })
}

/// Aplica una declaracion al estilo. `lado` permite aplicar a un lado concreto.
fn aplicar(estilo: &mut Estilo, decl: &Declaracion, padre: &Estilo, ctx: &Contexto) {
    let nombre = decl.nombre.as_str();
    let valor = &decl.valor;
    let em = estilo.font_size;

    // `inherit` / `initial` basicos para cualquier propiedad.
    if let Some(id) = valor.como_ident() {
        if id.eq_ignore_ascii_case("inherit") {
            match nombre {
                "color" => estilo.color = padre.color,
                "background-color" | "background" => estilo.fondo = padre.fondo,
                "font-family" => estilo.font_family = padre.font_family.clone(),
                "font-weight" => estilo.font_weight = padre.font_weight,
                "font-style" => estilo.font_italic = padre.font_italic,
                "text-align" => estilo.text_align = padre.text_align,
                "white-space" => estilo.white_space = padre.white_space,
                "line-height" => estilo.line_height = padre.line_height,
                "display" => estilo.display = padre.display,
                "width" => estilo.width = padre.width,
                "height" => estilo.height = padre.height,
                _ => {}
            }
            return;
        }
    }

    match nombre {
        "display" => {
            if let Some(id) = valor.como_ident() {
                estilo.display = match id.to_ascii_lowercase().as_str() {
                    "none" => Display::None,
                    "block" | "flex" | "grid" | "table" | "table-row" | "flow-root" => Display::Block,
                    "inline" | "contents" => Display::Inline,
                    "inline-block" | "inline-flex" | "inline-grid" | "inline-table" | "table-cell" => Display::InlineBlock,
                    "list-item" => Display::ListItem,
                    _ => estilo.display,
                };
            }
        }
        "color" => {
            if let Some(c) = valor.como_color() {
                estilo.color = c;
            }
        }
        "background-color" => {
            if let Some(c) = valor.como_color() {
                estilo.fondo = if c.a <= 0.0 { None } else { Some(c) };
            }
        }
        "background" => {
            // Comprende color, o `none`/`transparent`.
            if let Some(id) = valor.como_ident() {
                if id.eq_ignore_ascii_case("none") || id.eq_ignore_ascii_case("transparent") {
                    estilo.fondo = None;
                    return;
                }
            }
            for it in items_de(valor) {
                if let Some(c) = it.como_color() {
                    estilo.fondo = if c.a <= 0.0 { None } else { Some(c) };
                    return;
                }
            }
        }
        "font-size" => {
            // Ya se calcula antes por prioridad; se ignora aqui.
        }
        "font-family" => {
            let items = items_de(valor);
            for it in items {
                let nombre = match it {
                    ValorCss::Ident(s) => s,
                    ValorCss::Cadena(s) => s,
                    _ => continue,
                };
                let low = nombre.trim().trim_matches('"').trim_matches('\'').to_ascii_lowercase();
                if low.is_empty() {
                    continue;
                }
                estilo.font_family = match low.as_str() {
                    "sans-serif" | "system-ui" | "ui-sans-serif" | "-apple-system" | "segoe ui" | "arial" | "helvetica" | "verdana" | "tahoma" | "ubuntu" | "noto sans" => FamiliaFuente::Sans,
                    "serif" | "ui-serif" | "georgia" | "times" | "times new roman" | "garamond" => FamiliaFuente::Serif,
                    "monospace" | "ui-monospace" | "courier" | "courier new" | "consolas" => FamiliaFuente::Mono,
                    otro => FamiliaFuente::Nombre(otro.to_string()),
                };
                break;
            }
        }
        "font-weight" => {
            if let Some(id) = valor.como_ident() {
                match id.to_ascii_lowercase().as_str() {
                    "normal" => estilo.font_weight = 400,
                    "bold" | "bolder" => estilo.font_weight = 700,
                    "lighter" => estilo.font_weight = 300,
                    _ => {}
                }
            } else if let Some(n) = valor.como_numero() {
                estilo.font_weight = (n.round() as u16).clamp(100, 900);
            }
        }
        "font-style" => {
            if let Some(id) = valor.como_ident() {
                estilo.font_italic = matches!(id.to_ascii_lowercase().as_str(), "italic" | "oblique");
            }
        }
        "text-align" => {
            if let Some(id) = valor.como_ident() {
                estilo.text_align = match id.to_ascii_lowercase().as_str() {
                    "center" => Alineacion::Centro,
                    "right" | "end" => Alineacion::Derecha,
                    "justify" => Alineacion::Justificar,
                    "left" | "start" => Alineacion::Izquierda,
                    _ => estilo.text_align,
                };
            }
        }
        "line-height" => {
            if let Some(id) = valor.como_ident() {
                if id.eq_ignore_ascii_case("normal") {
                    estilo.line_height = None;
                }
            } else if let ValorCss::Numero(n) = valor {
                if *n > 0.0 {
                    estilo.line_height = Some(*n);
                }
            } else if let Some(l) = valor.como_largo() {
                let px = match l.unidad {
                    UnidadLargo::Pct => em * l.valor / 100.0,
                    otras => largo_a_px(Largo { valor: l.valor, unidad: otras }, em, ctx).unwrap_or(0.0),
                };
                if px > 0.0 && em > 0.0 {
                    estilo.line_height = Some(px / em);
                }
            }
        }
        "white-space" => {
            if let Some(id) = valor.como_ident() {
                estilo.white_space = match id.to_ascii_lowercase().as_str() {
                    "nowrap" => EspacioBlanco::Nowrap,
                    "pre" => EspacioBlanco::Pre,
                    "pre-wrap" | "break-spaces" => EspacioBlanco::PreWrap,
                    "pre-line" => EspacioBlanco::PreLine,
                    _ => EspacioBlanco::Normal,
                };
            }
        }
        "text-decoration" | "text-decoration-line" => {
            let items = items_de(valor);
            let mut nada = false;
            for it in &items {
                if let Some(id) = it.como_ident() {
                    match id.to_ascii_lowercase().as_str() {
                        "underline" => estilo.subrayado = true,
                        "line-through" => estilo.tachado = true,
                        "none" => nada = true,
                        _ => {}
                    }
                }
            }
            if nada {
                estilo.subrayado = false;
                estilo.tachado = false;
            }
        }
        "box-sizing" => {
            if let Some(id) = valor.como_ident() {
                estilo.box_sizing = if id.eq_ignore_ascii_case("border-box") {
                    BoxSizing::BorderBox
                } else {
                    BoxSizing::ContentBox
                };
            }
        }
        "opacity" => {
            if let Some(n) = valor.como_numero() {
                estilo.opacidad = n.clamp(0.0, 1.0);
            }
        }
        "width" => {
            if let Some(d) = resolver_dimension(valor, em, ctx) {
                estilo.width = d;
            }
        }
        "height" => {
            if let Some(d) = resolver_dimension(valor, em, ctx) {
                estilo.height = d;
            }
        }
        "min-width" => {
            if let Some(d) = resolver_dimension(valor, em, ctx) {
                estilo.min_width = d;
            }
        }
        "max-width" => {
            if let Some(d) = resolver_dimension(valor, em, ctx) {
                estilo.max_width = d;
            }
        }
        "min-height" => {
            if let Some(d) = resolver_dimension(valor, em, ctx) {
                estilo.min_height = d;
            }
        }
        "max-height" => {
            if let Some(d) = resolver_dimension(valor, em, ctx) {
                estilo.max_height = d;
            }
        }
        "margin" => {
            let items = items_de(valor);
            if let Some([t, r, b, l]) = expandir_cuatro(&items) {
                for (i, v) in [t, r, b, l].iter().enumerate() {
                    if let Some(d) = resolver_dimension(v, em, ctx) {
                        estilo.margin[i] = d;
                    }
                }
            }
        }
        "margin-top" | "margin-right" | "margin-bottom" | "margin-left" => {
            let i = match nombre {
                "margin-top" => 0,
                "margin-right" => 1,
                "margin-bottom" => 2,
                _ => 3,
            };
            if let Some(d) = resolver_dimension(valor, em, ctx) {
                estilo.margin[i] = d;
            }
        }
        "padding" => {
            let items = items_de(valor);
            if let Some(cuatro) = expandir_cuatro(&items) {
                for (i, v) in cuatro.iter().enumerate() {
                    if let Some(l) = v.como_largo() {
                        let mut l = resolver_largo(l, em, ctx);
                        if l.unidad == UnidadLargo::Px && l.valor < 0.0 {
                            l.valor = 0.0;
                        }
                        estilo.padding[i] = l;
                    }
                }
            }
        }
        "padding-top" | "padding-right" | "padding-bottom" | "padding-left" => {
            let i = match nombre {
                "padding-top" => 0,
                "padding-right" => 1,
                "padding-bottom" => 2,
                _ => 3,
            };
            if let Some(l) = valor.como_largo() {
                let mut l = resolver_largo(l, em, ctx);
                if l.unidad == UnidadLargo::Px && l.valor < 0.0 {
                    l.valor = 0.0;
                }
                estilo.padding[i] = l;
            }
        }
        "border" => {
            let items = items_de(valor);
            let mut ancho: Option<f32> = None;
            let mut estilo_b: Option<EstiloBorde> = None;
            let mut color: Option<Color> = None;
            for it in &items {
                if let Some(id) = it.como_ident() {
                    if let Some(e) = borde_estilo_de(id) {
                        estilo_b = Some(e);
                        continue;
                    }
                    if let Some(a) = borde_ancho_de(id) {
                        ancho = Some(a);
                        continue;
                    }
                }
                if let Some(c) = it.como_color() {
                    color = Some(c);
                } else if let Some(l) = it.como_largo() {
                    ancho = largo_a_px(l, em, ctx);
                }
            }
            // `border: solid` sin ancho usa medium (3px).
            let ancho = ancho.unwrap_or(3.0);
            let estilo_b = estilo_b.unwrap_or(EstiloBorde::Solid);
            for i in 0..4 {
                estilo.border_style[i] = estilo_b;
                estilo.border_width[i] = if estilo_b == EstiloBorde::None { 0.0 } else { ancho.max(0.0) };
                if let Some(c) = color {
                    estilo.border_color[i] = c;
                } else {
                    estilo.border_color[i] = estilo.color;
                }
            }
        }
        "border-width" => {
            let items = items_de(valor);
            if let Some(cuatro) = expandir_cuatro(&items) {
                for (i, v) in cuatro.iter().enumerate() {
                    if let Some(id) = v.como_ident() {
                        if let Some(a) = borde_ancho_de(id) {
                            estilo.border_width[i] = if estilo.border_style[i] == EstiloBorde::None { 0.0 } else { a };
                        }
                    } else if let Some(l) = v.como_largo() {
                        let a = largo_a_px(l, em, ctx).unwrap_or(0.0).max(0.0);
                        estilo.border_width[i] = if estilo.border_style[i] == EstiloBorde::None { 0.0 } else { a };
                    }
                }
            }
        }
        "border-style" => {
            let items = items_de(valor);
            if let Some(cuatro) = expandir_cuatro(&items) {
                for (i, v) in cuatro.iter().enumerate() {
                    if let Some(id) = v.como_ident() {
                        if let Some(e) = borde_estilo_de(id) {
                            estilo.border_style[i] = e;
                            if e == EstiloBorde::None {
                                estilo.border_width[i] = 0.0;
                            } else if estilo.border_width[i] == 0.0 {
                                estilo.border_width[i] = 3.0;
                            }
                        }
                    }
                }
            }
        }
        "border-color" => {
            let items = items_de(valor);
            if let Some(cuatro) = expandir_cuatro(&items) {
                for (i, v) in cuatro.iter().enumerate() {
                    if let Some(c) = v.como_color() {
                        estilo.border_color[i] = c;
                    }
                }
            }
        }
        "border-radius" => {
            let items = items_de(valor);
            if let Some(cuatro) = expandir_cuatro(&items) {
                for (i, v) in cuatro.iter().enumerate() {
                    if let Some(l) = v.como_largo() {
                        // redondeo: porcentaje se aproxima a 0 por ahora
                        if let Some(px) = largo_a_px(l, em, ctx) {
                            estilo.border_radius[i] = px.max(0.0);
                        }
                    }
                }
            }
        }
        "border-top" | "border-right" | "border-bottom" | "border-left" => {
            let i = match nombre {
                "border-top" => 0,
                "border-right" => 1,
                "border-bottom" => 2,
                _ => 3,
            };
            let items = items_de(valor);
            let mut ancho: Option<f32> = None;
            let mut estilo_b: Option<EstiloBorde> = None;
            let mut color: Option<Color> = None;
            for it in &items {
                if let Some(id) = it.como_ident() {
                    if let Some(e) = borde_estilo_de(id) {
                        estilo_b = Some(e);
                        continue;
                    }
                    if let Some(a) = borde_ancho_de(id) {
                        ancho = Some(a);
                        continue;
                    }
                }
                if let Some(c) = it.como_color() {
                    color = Some(c);
                } else if let Some(l) = it.como_largo() {
                    ancho = largo_a_px(l, em, ctx);
                }
            }
            let ancho = ancho.unwrap_or(3.0);
            let estilo_b = estilo_b.unwrap_or(EstiloBorde::Solid);
            estilo.border_style[i] = estilo_b;
            estilo.border_width[i] = if estilo_b == EstiloBorde::None { 0.0 } else { ancho.max(0.0) };
            estilo.border_color[i] = color.unwrap_or(estilo.color);
        }
        "border-top-width" | "border-right-width" | "border-bottom-width" | "border-left-width" => {
            let i = match nombre {
                "border-top-width" => 0,
                "border-right-width" => 1,
                "border-bottom-width" => 2,
                _ => 3,
            };
            let ancho = if let Some(id) = valor.como_ident() {
                borde_ancho_de(id)
            } else if let Some(l) = valor.como_largo() {
                largo_a_px(l, em, ctx)
            } else {
                None
            };
            if let Some(a) = ancho {
                estilo.border_width[i] = if estilo.border_style[i] == EstiloBorde::None { 0.0 } else { a.max(0.0) };
            }
        }
        "border-top-style" | "border-right-style" | "border-bottom-style" | "border-left-style" => {
            let i = match nombre {
                "border-top-style" => 0,
                "border-right-style" => 1,
                "border-bottom-style" => 2,
                _ => 3,
            };
            if let Some(id) = valor.como_ident() {
                if let Some(e) = borde_estilo_de(id) {
                    estilo.border_style[i] = e;
                    if e == EstiloBorde::None {
                        estilo.border_width[i] = 0.0;
                    } else if estilo.border_width[i] == 0.0 {
                        estilo.border_width[i] = 3.0;
                    }
                }
            }
        }
        "border-top-color" | "border-right-color" | "border-bottom-color" | "border-left-color" => {
            let i = match nombre {
                "border-top-color" => 0,
                "border-right-color" => 1,
                "border-bottom-color" => 2,
                _ => 3,
            };
            if let Some(c) = valor.como_color() {
                estilo.border_color[i] = c;
            }
        }
        _ => {}
    }
}

/// Valores por defecto del agente de usuario (aproximacion de HTML).
fn aplicar_ua(estilo: &mut Estilo, tag: &str, padre: Option<&Estilo>) {
    let em = estilo.font_size;
    let px = |v: f32| Dimension::px(v);
    let set_margin = |e: &mut Estilo, t: f32, r: f32, b: f32, l: f32| {
        e.margin = [px(t), px(r), px(b), px(l)];
    };
    match tag {
        "head" | "style" | "script" | "title" | "meta" | "link" | "base" | "noscript" | "template" | "param" | "source" => {
            estilo.display = Display::None;
        }
        "html" | "body" | "div" | "p" | "header" | "main" | "section" | "article" | "nav" | "footer" | "aside" | "form" | "fieldset" | "figure" | "figcaption" | "blockquote" | "hr" | "ul" | "ol" | "dl" | "dt" | "dd" | "address" | "details" | "summary" | "dialog" | "hgroup" | "menu" | "dir" => {
            estilo.display = Display::Block;
        }
        "li" => {
            estilo.display = Display::ListItem;
        }
        "table" => estilo.display = Display::Block,
        "tr" | "thead" | "tbody" | "tfoot" => estilo.display = Display::Block,
        "td" | "th" => estilo.display = Display::InlineBlock,
        "span" | "a" | "strong" | "b" | "em" | "i" | "small" | "big" | "code" | "kbd" | "samp" | "tt" | "label" | "u" | "s" | "strike" | "sub" | "sup" | "mark" | "abbr" | "cite" | "q" | "var" | "dfn" | "time" | "bdi" | "bdo" | "wbr" | "font" => {
            estilo.display = Display::Inline;
        }
        "img" | "button" | "input" | "select" | "textarea" | "svg" | "canvas" | "video" | "audio" => {
            estilo.display = Display::InlineBlock;
        }
        "br" => estilo.display = Display::Inline,
        _ => {}
    }
    match tag {
        "html" => {}
        "body" => {
            // margin: 8px del navegador solo si no hay padre? Se aplica siempre como base.
            set_margin(estilo, 8.0, 8.0, 8.0, 8.0);
        }
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            let (factor, mt, mb) = match tag {
                "h1" => (2.0, 0.67, 0.67),
                "h2" => (1.5, 0.83, 0.83),
                "h3" => (1.17, 1.0, 1.0),
                "h4" => (1.0, 1.33, 1.33),
                "h5" => (0.83, 1.67, 1.67),
                _ => (0.67, 2.33, 2.33),
            };
            let base = padre.map(|p| p.font_size).unwrap_or(estilo.font_size);
            estilo.font_size = (base * factor).clamp(1.0, 300.0);
            estilo.font_weight = 700;
            set_margin(estilo, base * mt, 0.0, base * mb, 0.0);
        }
        "p" => {
            let base = padre.map(|p| p.font_size).unwrap_or(16.0);
            set_margin(estilo, base, 0.0, base, 0.0);
        }
        "strong" | "b" => estilo.font_weight = 700,
        "em" | "i" | "cite" | "var" | "dfn" => estilo.font_italic = true,
        "small" => estilo.font_size = (estilo.font_size * 0.833).max(1.0),
        "big" => estilo.font_size = (estilo.font_size * 1.167).min(300.0),
        "u" => estilo.subrayado = true,
        "s" | "strike" => estilo.tachado = true,
        "a" => {
            if padre.is_some_and(|p| p.color == Estilo::negro()) {
                // Negro por defecto; en CSS real el enlace es azul.
            }
            estilo.color = Color::new(0, 0, 238);
            estilo.subrayado = true;
        }
        "code" | "kbd" | "samp" | "tt" => {
            estilo.font_family = FamiliaFuente::Mono;
        }
        "pre" => {
            estilo.font_family = FamiliaFuente::Mono;
            estilo.white_space = EspacioBlanco::Pre;
            let base = padre.map(|p| p.font_size).unwrap_or(16.0);
            set_margin(estilo, base, 0.0, base, 0.0);
        }
        "ul" | "ol" | "dl" => {
            let base = padre.map(|p| p.font_size).unwrap_or(16.0);
            set_margin(estilo, base, 0.0, base, 0.0);
            estilo.padding[3] = Largo::px(40.0);
        }
        "blockquote" => {
            let base = padre.map(|p| p.font_size).unwrap_or(16.0);
            set_margin(estilo, base, 40.0, base, 40.0);
        }
        "hr" => {
            let base = padre.map(|p| p.font_size).unwrap_or(16.0);
            set_margin(estilo, base * 0.5, 0.0, base * 0.5, 0.0);
            estilo.border_style[0] = EstiloBorde::Solid;
            estilo.border_width[0] = 1.0;
            estilo.border_color[0] = Color::new(128, 128, 128);
        }
        "mark" => {
            estilo.fondo = Some(Color::new(255, 255, 0));
            estilo.color = Color::new(0, 0, 0);
        }
        "sub" | "sup" => estilo.font_size = (estilo.font_size * 0.75).max(1.0),
        _ => {}
    }
    let _ = em;
}

/// Una entrada lista para la cascada.
struct Candidata<'a> {
    importante: bool,
    origen: Origen,
    especificidad: u32,
    orden: usize,
    decl: &'a Declaracion,
}

impl Candidata<'_> {
    /// Clave de precedencia de la cascada CSS, de menor a mayor prioridad.
    ///
    /// - Normales: origen (Agente < Usuario < Autor < EnLinea) → especificidad → orden.
    /// - `!important`: origen invertido (EnLinea/Autor < Usuario < Agente) → especificidad → orden.
    ///   Dentro del autor, lo importante en linea gana a lo importante de hoja.
    fn clave(&self) -> (u8, u8, u32, usize) {
        let prioridad_origen = if self.importante {
            self.origen.rango_importante()
        } else {
            self.origen.rango_normal()
        };
        (self.importante as u8, prioridad_origen, self.especificidad, self.orden)
    }
}

/// Calcula los estilos de todos los nodos elemento del documento.
/// Clave: direccion del `Node` (`Rc::as_ptr`).
pub fn calcular_estilos(
    doc: &Handle,
    hojas: &[Hoja],
    ancho_vista: f32,
    alto_vista: f32,
) -> HashMap<usize, Estilo> {
    let mut mapa: HashMap<usize, Estilo> = HashMap::new();
    let mut ctx = Contexto::nuevo(ancho_vista, alto_vista);
    let mut orden: usize = 0;
    // Precontar orden global por hoja para que sea estable.
    let mut base_orden_hoja: Vec<usize> = Vec::with_capacity(hojas.len());
    for _h in hojas {
        base_orden_hoja.push(orden);
        orden += 100_000;
    }
    let mut inline_orden: usize = 1_000_000_000;
    calcular_nodo(doc, None, None, hojas, &base_orden_hoja, &mut inline_orden, &mut ctx, &mut mapa);
    mapa
}

fn clave(handle: &Handle) -> usize {
    std::rc::Rc::as_ptr(handle) as usize
}

#[allow(clippy::too_many_arguments)]
fn calcular_nodo(
    handle: &Handle,
    estilo_padre: Option<&Estilo>,
    padre_ru: Option<&Handle>,
    hojas: &[Hoja],
    base_orden: &[usize],
    inline_orden: &mut usize,
    ctx: &mut Contexto,
    mapa: &mut HashMap<usize, Estilo>,
) {
    let tag = match &handle.data {
        NodeData::Element { name, .. } => name.local.to_string(),
        _ => {
            // Documento u otro nodo contenedor: sus hijos elementos heredan del
            // mismo padre que tendria este nodo.
            for hijo in dom::hijos(handle) {
                calcular_nodo(&hijo, estilo_padre, padre_ru, hojas, base_orden, inline_orden, ctx, mapa);
            }
            return;
        }
    };
    let _ = padre_ru;

    let mut estilo = match estilo_padre {
        Some(p) => Estilo::heredado(p),
        None => Estilo::raiz(),
    };

    // 1) Reunir candidatas de la cascada.
    let mut candidatas: Vec<Candidata> = Vec::new();
    let elem = Elem::nuevo(handle.clone());

    // 1a) Hojas (autor, usuario o agente), cada una con su origen.
    for (i_hoja, hoja) in hojas.iter().enumerate() {
        for (i_regla, regla) in hoja.reglas.iter().enumerate() {
            if let Some(esp) = especificidad_coincidente(&elem, &regla.selectores) {
                for (i_decl, d) in regla.declaraciones.iter().enumerate() {
                    candidatas.push(Candidata {
                        importante: d.importante,
                        origen: hoja.origen,
                        especificidad: esp,
                        orden: base_orden[i_hoja] + i_regla * 1000 + i_decl,
                        decl: d,
                    });
                }
            }
        }
    }

    // 1b) Atributo `style=""` en linea (origen EnLinea).
    let inline: Vec<Declaracion> = dom::atributo(handle, "style")
        .map(|s| parsear_estilo_inline(&s))
        .unwrap_or_default();
    for d in &inline {
        *inline_orden += 1;
        candidatas.push(Candidata {
            importante: d.importante,
            origen: Origen::EnLinea,
            especificidad: 0,
            orden: *inline_orden,
            decl: d,
        });
    }
    candidatas.sort_by_key(|c| c.clave());

    // 2) UA primero (base), con defaults por etiqueta.
    aplicar_ua(&mut estilo, &tag, estilo_padre);

    // 3) Tamano de fuente efectivo: ultima declaracion `font-size` que gane,
    //    relativa al tamano heredado del padre.
    let padre_px = estilo_padre.map(|p| p.font_size).unwrap_or(16.0);
    if estilo_padre.is_none() {
        ctx.raiz_fuente = 16.0;
    }
    for c in &candidatas {
        if c.decl.nombre == "font-size" {
            if let Some(px) = calcular_font_size(&c.decl.valor, padre_px, ctx) {
                estilo.font_size = px;
            }
        }
    }
    if estilo_padre.is_none() {
        ctx.raiz_fuente = estilo.font_size;
    }

    // 4) Resto de propiedades en orden de cascada. `inherit` lee del padre (o
    //    de la base del propio elemento si es raiz).
    let padre_ref: Estilo = match estilo_padre {
        Some(p) => p.clone(),
        None => estilo.clone(),
    };
    for c in &candidatas {
        if c.decl.nombre == "font-size" {
            continue;
        }
        aplicar(&mut estilo, c.decl, &padre_ref, ctx);
    }

    // 5) `display: none` para descendientes de head, etc. ya aplicado por tag.
    mapa.insert(clave(handle), estilo.clone());

    // 6) Hijos: solo elementos. Texto y comentarios no tienen estilo propio.
    for hijo in dom::hijos(handle) {
        if dom::es_elemento(&hijo) {
            calcular_nodo(&hijo, Some(&estilo), Some(handle), hojas, base_orden, inline_orden, ctx, mapa);
        }
    }
}

/// Atajo de alto nivel: parsea el documento y calcula sus estilos.
pub fn estilos_documento(doc: &Handle, ancho: f32, alto: f32) -> HashMap<usize, Estilo> {
    let hojas = hojas_del_documento(doc);
    calcular_estilos(doc, &hojas, ancho, alto)
}

/// Calcula estilos anadiendo una hoja de usuario (origen `Usuario`) a las del
/// documento; las del documento son del autor. Util para CSS de usuario.
pub fn estilos_documento_con_usuario(
    doc: &Handle,
    css_usuario: &str,
    ancho: f32,
    alto: f32,
) -> HashMap<usize, Estilo> {
    let mut hojas = vec![parsear_hoja_de(css_usuario, Origen::Usuario)];
    hojas.extend(hojas_del_documento(doc));
    calcular_estilos(doc, &hojas, ancho, alto)
}

/// Devuelve el estilo de un handle si fue calculado.
pub fn estilo_de<'a>(mapa: &'a HashMap<usize, Estilo>, handle: &Handle) -> Option<&'a Estilo> {
    mapa.get(&clave(handle))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn estilos(html: &str) -> (Handle, HashMap<usize, Estilo>) {
        let doc = dom::parsear(html);
        let mapa = estilos_documento(&doc, 800.0, 600.0);
        (doc, mapa)
    }

    #[test]
    fn cascada_simple_y_herencia() {
        let doc = dom::parsear(
            "<html><head><style>body { margin: 0; padding: 48px; background-color: #ffffff; color: #111111; font-family: sans-serif; font-size: 36px; } h1 { margin: 0; color: #111111; font-size: 48px; }</style></head><body><h1>Hola mundo</h1></body></html>",
        );
        let mapa = estilos_documento(&doc, 800.0, 600.0);
        let body = dom::buscar(&doc, "body").unwrap();
        let h1 = dom::buscar(&doc, "h1").unwrap();
        let eb = estilo_de(&mapa, &body).unwrap();
        let eh = estilo_de(&mapa, &h1).unwrap();
        assert_eq!(eb.fondo, Some(Color::new(255, 255, 255)));
        assert_eq!(eb.color, Color::new(17, 17, 17));
        assert_eq!(eb.font_size, 36.0);
        assert_eq!(eb.padding[0], Largo::px(48.0));
        assert_eq!(eb.margin[0], Dimension::px(0.0));
        assert_eq!(eh.font_size, 48.0);
        assert_eq!(eh.color, Color::new(17, 17, 17));
        // h1 hereda la familia del body
        assert_eq!(eh.font_family, FamiliaFuente::Sans);
    }

    #[test]
    fn cajas_de_estilos() {
        let doc = dom::parsear(
            "<html><head><style>.caja-roja { width: 240px; height: 80px; margin: 0 0 16px 0; padding: 12px; background-color: #d64545; color: #ffffff; font-size: 18px; } .caja-azul { width: 360px; height: 100px; margin: 0 0 16px 0; padding: 12px; background-color: #2d6cb5; color: #ffffff; font-size: 18px; }</style></head><body><div class=\"caja-roja\">Caja roja</div><div class=\"caja-azul\">Caja azul mas ancha</div></body></html>",
        );
        let mapa = estilos_documento(&doc, 800.0, 600.0);
        let mut cajas = Vec::new();
        dom::recorrer_elementos(&doc, &mut |h| {
            if let Some(c) = dom::atributo(h, "class") {
                if c.contains("caja") {
                    cajas.push(estilo_de(&mapa, h).unwrap().clone());
                }
            }
        });
        assert_eq!(cajas.len(), 2);
        assert_eq!(cajas[0].width, Dimension::Largo(Largo::px(240.0)));
        assert_eq!(cajas[0].height, Dimension::Largo(Largo::px(80.0)));
        assert_eq!(cajas[0].padding[0], Largo::px(12.0));
        assert_eq!(cajas[0].margin[2], Dimension::px(16.0));
        assert_eq!(cajas[0].fondo, Some(Color::new(214, 69, 69)));
        assert_eq!(cajas[1].width, Dimension::Largo(Largo::px(360.0)));
    }

    #[test]
    fn especificidad_e_inline() {
        let doc = dom::parsear(
            "<html><head><style>p { color: red; } .x { color: green; } #y { color: blue; } body { margin: 8px } p.x { margin: 0 }</style></head><body><p class=\"x\" id=\"y\" style=\"color: #000\">hola</p></body></html>",
        );
        let mapa = estilos_documento(&doc, 800.0, 600.0);
        let p = dom::buscar(&doc, "p").unwrap();
        let e = estilo_de(&mapa, &p).unwrap();
        assert_eq!(e.color, Color::new(0, 0, 0));
        assert_eq!(e.margin[0], Dimension::px(0.0));
        assert_eq!(e.margin[1], Dimension::px(0.0));
    }

    #[test]
    fn unidades_relativas() {
        let doc = dom::parsear(
            "<html><head><style>html { font-size: 20px } body { margin: 0 } div { font-size: 2em; width: 50%; padding: 1rem; margin: 10% 0 }</style></head><body><div>x</div></body></html>",
        );
        let mapa = estilos_documento(&doc, 800.0, 600.0);
        let d = dom::buscar(&doc, "div").unwrap();
        let e = estilo_de(&mapa, &d).unwrap();
        assert_eq!(e.font_size, 40.0);
        assert_eq!(e.width, Dimension::Largo(Largo { valor: 50.0, unidad: UnidadLargo::Pct }));
        assert_eq!(e.padding[0], Largo::px(20.0));
        assert_eq!(e.margin[0], Dimension::Largo(Largo { valor: 10.0, unidad: UnidadLargo::Pct }));
    }

    #[test]
    fn ua_h1_y_bordes() {
        let (doc, mapa) = estilos("<h1>Hola</h1>");
        let h1 = dom::buscar(&doc, "h1").unwrap();
        let e = estilo_de(&mapa, &h1).unwrap();
        assert_eq!(e.font_size, 32.0);
        assert_eq!(e.font_weight, 700);
        assert_eq!(e.display, Display::Block);
    }

    #[test]
    fn bordes_y_herencia_de_estados() {
        let doc = dom::parsear(
            "<html><head><style>div { border: 2px solid #00ff00; } a[href] { color: #123456 }</style></head><body><div><a href=\"#\">x</a></div></body></html>",
        );
        let mapa = estilos_documento(&doc, 800.0, 600.0);
        let div = dom::buscar(&doc, "div").unwrap();
        let a = dom::buscar(&doc, "a").unwrap();
        let ed = estilo_de(&mapa, &div).unwrap();
        let ea = estilo_de(&mapa, &a).unwrap();
        assert_eq!(ed.border_width[0], 2.0);
        assert_eq!(ed.border_style[0], EstiloBorde::Solid);
        assert_eq!(ed.border_color[0], Color::new(0, 255, 0));
        assert_eq!(ea.color, Color::new(0x12, 0x34, 0x56));
    }

    fn estilo_de_selector(html: &str, tag: &str) -> Estilo {
        let (doc, mapa) = estilos(html);
        let h = dom::buscar(&doc, tag).unwrap();
        estilo_de(&mapa, &h).unwrap().clone()
    }

    #[test]
    fn important_de_autor_gana_a_selector_mas_especifico() {
        let e = estilo_de_selector(
            "<html><head><style>p { color: #ff0000 !important; } #x { color: #0000ff; }</style></head><body><p id=\"x\">Hola</p></body></html>",
            "p",
        );
        assert_eq!(e.color, Color::new(255, 0, 0));
    }

    #[test]
    fn inline_pierde_ante_important_de_autor_y_gana_a_normal() {
        // El atributo style sin !important es el origen mas alto de lo normal.
        let e = estilo_de_selector(
            "<html><head><style>p { color: #00ff00; }</style></head><body><p style=\"color: #0000ff\">Hola</p></body></html>",
            "p",
        );
        assert_eq!(e.color, Color::new(0, 0, 255));

        // Pero pierde frente a un !important del autor (hoja).
        let e = estilo_de_selector(
            "<html><head><style>p { color: #ff0000 !important; }</style></head><body><p style=\"color: #0000ff\">Hola</p></body></html>",
            "p",
        );
        assert_eq!(e.color, Color::new(255, 0, 0));

        // Y tambien frente a un !important de hoja con selector menos especifico.
        let e = estilo_de_selector(
            "<html><head><style>* { color: #ff0000 !important; }</style></head><body><p id=\"x\" style=\"color: #0000ff\">Hola</p></body></html>",
            "p",
        );
        assert_eq!(e.color, Color::new(255, 0, 0));
    }

    #[test]
    fn inline_important_gana_a_hoja_important() {
        let e = estilo_de_selector(
            "<html><head><style>#x { color: #ff0000 !important; }</style></head><body><p id=\"x\" style=\"color: #0000ff !important\">Hola</p></body></html>",
            "p",
        );
        assert_eq!(e.color, Color::new(0, 0, 255));

        // Dentro del mismo origen, el orden decide entre normales e importantes.
        let e = estilo_de_selector(
            "<html><head><style>p { color: #00ff00 !important; } p { color: #ff0000 !important; }</style></head><body><p>Hola</p></body></html>",
            "p",
        );
        assert_eq!(e.color, Color::new(255, 0, 0));
    }

    #[test]
    fn important_por_origen_usuario_y_agente() {
        // Hoja de usuario: su normal pierde frente a lo normal del autor (hoja o
        // inline), pero su !important gana al !important del autor.
        let html = "<html><head><style>p { color: #0000ff; font-size: 20px }</style></head><body><p style=\"color: #000000; width: 10px !important\">Hola</p></body></html>";
        let doc = dom::parsear(html);
        let css_usuario = "p { color: #00ff00; font-size: 30px !important; width: 50px !important }";
        let mapa = estilos_documento_con_usuario(&doc, css_usuario, 800.0, 600.0);
        let p = dom::buscar(&doc, "p").unwrap();
        let e = estilo_de(&mapa, &p).unwrap();
        // El inline normal del autor gana al normal del usuario (y a la hoja).
        assert_eq!(e.color, Color::new(0, 0, 0));
        // Importante de usuario gana a normal de autor y a inline !important
        // (lo importante en linea es del origen autor).
        assert_eq!(e.width, Dimension::Largo(Largo::px(50.0)));
        assert_eq!(e.font_size, 30.0);

        // Agente !important gana incluso al usuario !important.
        let hojas = vec![
            parsear_hoja_de("p { color: #00ff00 !important; width: 50px !important }", Origen::Usuario),
            parsear_hoja_de("p { color: #ff0000 !important }", Origen::Agente),
        ];
        let mapa = calcular_estilos(&doc, &hojas, 800.0, 600.0);
        let e = estilo_de(&mapa, &p).unwrap();
        assert_eq!(e.color, Color::new(255, 0, 0));
        assert_eq!(e.width, Dimension::Largo(Largo::px(50.0)));
    }

    #[test]
    fn rangos_de_rango_en_estilos_calculados() {
        let doc = dom::parsear(
            "<html><head><style>body { margin: 0 } .caja { width: [min: 10px | max: 40px]; height: [min: 20px | max: 100px]; font-size: [min: 20px | max: 60px]; color: [min: #000000 | max: #ffffff]; background-color: [min: #ff0000 | max: #0000ff]; opacity: [min: 0 | max: 1]; padding: [min: 4px | max: 12px] 0 }</style></head><body><div class=\"caja\">Hola</div></body></html>",
        );
        let mapa = estilos_documento(&doc, 800.0, 600.0);
        let div = dom::buscar(&doc, "div").unwrap();
        let e = estilo_de(&mapa, &div).unwrap();
        // Rango::valor(0.5): 25px y 60px (no se recorta a 300px de fuente).
        assert_eq!(e.width, Dimension::Largo(Largo::px(25.0)));
        assert_eq!(e.height, Dimension::Largo(Largo::px(60.0)));
        assert_eq!(e.font_size, 40.0);
        // Colores interpolados al 50 % con Catalogo::interpolar_color.
        assert_eq!(e.color, Color::new(127, 127, 127));
        assert_eq!(e.fondo, Some(Color::interpolar(Color::new(255, 0, 0), Color::new(0, 0, 255), 0.5)));
        assert_eq!(e.opacidad, 0.5);
        assert_eq!(e.padding[0], Largo::px(8.0));
        assert_eq!(e.padding[1], Largo::px(0.0));
    }

    #[test]
    fn rango_con_inline_important_e_importante() {
        let e = estilo_de_selector(
            "<html><head><style>p { color: #ff0000 !important; }</style></head><body><p style=\"color: [min: #000000 | max: #ffffff]\">Hola</p></body></html>",
            "p",
        );
        assert_eq!(e.color, Color::new(255, 0, 0));

        let e = estilo_de_selector(
            "<html><head><style>p { color: #ff0000; }</style></head><body><p style=\"color: [min: #000000 | max: #ffffff]\">Hola</p></body></html>",
            "p",
        );
        assert_eq!(e.color, Color::new(127, 127, 127));

        // Rango dentro de un shorthand con !important de hoja.
        let e = estilo_de_selector(
            "<html><head><style>p { padding: 0; } #x { padding: [min: 8px | max: 16px] !important; }</style></head><body><p id=\"x\" style=\"padding: 1px\">Hola</p></body></html>",
            "p",
        );
        assert_eq!(e.padding[0], Largo::px(12.0));
    }

    #[test]
    fn render_refleja_important_y_rango() {
        // Caso de auditoria (Terbrowser--opinion-1): p !important rojo contra
        // #x azul debe pintar rojo. Y una caja con fondo por rango
        // [rojo | azul] al 50 % debe pintar el color interpolado.
        let html = r#"<html><head><style>
            body { margin: 0; background-color: #ffffff; }
            p { color: #ff0000 !important; font-size: 48px; margin: 0 }
            #x { color: #0000ff; }
            .caja { width: [min: 100px | max: 300px]; height: 100px; background-color: [min: #ff0000 | max: #0000ff]; }
        </style></head><body><p id="x">Hola</p><div class="caja"></div></body></html>"#;
        let pixmap = crate::render(html, 400, 300).unwrap();
        let px = |x: u32, y: u32| -> [u8; 4] {
            let i = ((y * 400 + x) * 4) as usize;
            [pixmap.data()[i], pixmap.data()[i + 1], pixmap.data()[i + 2], pixmap.data()[i + 3]]
        };
        // La caja mide 200 px (50 % entre 100 y 300) y pinta #7f007f (50 % entre
        // rojo y azul). 400/2=200: dentro (x=190) hay color, fuera (x=210) blanco.
        assert_eq!(px(20, 120), [0x7f, 0x00, 0x7f, 255]);
        assert_eq!(px(190, 120), [0x7f, 0x00, 0x7f, 255]);
        assert_eq!(px(210, 120), [255, 255, 255, 255]);
        // El texto del parrafo es rojo (p !important gana a #x).
        let mut rojos = 0usize;
        for y in 0..60u32 {
            for x in 0..120u32 {
                let c = px(x, y);
                if c[0] > 200 && c[1] < 80 && c[2] < 80 {
                    rojos += 1;
                }
            }
        }
        assert!(rojos > 50, "el texto deberia ser rojo, pixeles rojos: {}", rojos);
    }
}
