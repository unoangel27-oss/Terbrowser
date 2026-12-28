//! Layout: convierte el DOM + estilos calculados en un arbol de cajas con
//! geometria en pixeles (block flow, inline flow con ajuste de linea, cajas
//! con width/height/padding/border/margin y texto).
//!
//! Es un layout de una pasada para el flujo normal (sin floats, posiciones
//! absolutas ni flex/grid reales). Los margenes verticales adyacentes se
//! colapsan como max(anterior, siguiente).

use std::collections::HashMap;

use markup5ever_rcdom::{Handle, NodeData};
use rango::Color;

use crate::css::{Largo, UnidadLargo};
use crate::dom;
use crate::paint::{ancho_texto, metricas_texto};
use crate::style::{
    Alineacion, BoxSizing, Dimension, Display, EspacioBlanco, Estilo, EstiloBorde,
};

/// Rectangulo en pixeles (x, y = esquina superior izquierda).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w: w.max(0.0), h: h.max(0.0) }
    }
    pub fn derecha(&self) -> f32 {
        self.x + self.w
    }
    pub fn abajo(&self) -> f32 {
        self.y + self.h
    }
    pub fn contiene(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.derecha() && py >= self.y && py < self.abajo()
    }
}

/// Un lado de borde ya resuelto.
#[derive(Debug, Clone, PartialEq)]
pub struct BordeLado {
    pub ancho: f32,
    pub color: Color,
    pub estilo: EstiloBorde,
}

impl BordeLado {
    pub fn ninguno() -> Self {
        Self { ancho: 0.0, color: Color::new(0, 0, 0), estilo: EstiloBorde::None }
    }
}

/// Fragmento de texto ya colocado en la pagina.
#[derive(Debug, Clone)]
pub struct TextoPintado {
    pub texto: String,
    pub x: f32,
    pub line_top: f32,
    pub line_h: f32,
    pub baseline: f32,
    pub ancho: f32,
    pub estilo: Estilo,
    pub opacidad: f32,
}

/// Contenido pintable dentro de una caja, en orden de pintado.
#[derive(Debug, Clone)]
pub enum Contenido {
    Caja(Caja),
    Texto(TextoPintado),
}

/// Caja generada por layout. `x, y, ancho, alto` son la border-box.
#[derive(Debug, Clone)]
pub struct Caja {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
    pub margen: [f32; 4], // top, right, bottom, left
    pub radio: f32,
    pub fondo: Option<Color>,
    pub bordes: [BordeLado; 4], // top, right, bottom, left
    pub opacidad: f32,
    pub contenido: Vec<Contenido>,
}

impl Caja {
    /// Desplaza la caja y todo su contenido.
    pub fn trasladar(&mut self, dx: f32, dy: f32) {
        self.x += dx;
        self.y += dy;
        for c in &mut self.contenido {
            match c {
                Contenido::Caja(cc) => cc.trasladar(dx, dy),
                Contenido::Texto(t) => {
                    t.x += dx;
                    t.line_top += dy;
                    t.baseline += dy;
                }
            }
        }
    }

    /// Recorre todas las cajas (preorden) aplicando `f`.
    pub fn recorrer<F: FnMut(&Caja)>(&self, f: &mut F) {
        f(self);
        for c in &self.contenido {
            match c {
                Contenido::Caja(cc) => cc.recorrer(f),
                Contenido::Texto(_) => {}
            }
        }
    }

    /// Recolecta todos los fragmentos de texto en orden de pintado.
    pub fn textos(&self) -> Vec<&TextoPintado> {
        let mut out = Vec::new();
        fn rec<'a>(c: &'a Caja, out: &mut Vec<&'a TextoPintado>) {
            for x in &c.contenido {
                match x {
                    Contenido::Caja(cc) => rec(cc, out),
                    Contenido::Texto(t) => out.push(t),
                }
            }
        }
        rec(self, &mut out);
        out
    }
}

/// Contexto de layout: viewport + estilos calculados.
pub struct Vista<'a> {
    pub ancho: f32,
    pub alto: f32,
    pub estilos: &'a HashMap<usize, Estilo>,
}

impl<'a> Vista<'a> {
    pub fn estilo(&self, handle: &Handle) -> Option<&'a Estilo> {
        self.estilos.get(&clave(handle))
    }
}

fn clave(handle: &Handle) -> usize {
    std::rc::Rc::as_ptr(handle) as usize
}

/// Construye el arbol de layout a partir del documento y sus estilos.
pub fn construir(
    doc: &Handle,
    estilos: &HashMap<usize, Estilo>,
    ancho: f32,
    alto: f32,
) -> Option<Caja> {
    let vista = Vista { ancho, alto, estilos };
    let html = dom::buscar(doc, "html")?;
    let estilo = vista.estilo(&html)?.clone();
    if estilo.display == Display::None {
        return None;
    }
    Some(layout_caja(&html, &estilo, ancho, Some(alto), 0.0, 0.0, &vista, 1.0, false))
}

fn px_largo(l: Largo, base: f32) -> f32 {
    if l.unidad == UnidadLargo::Pct {
        base * l.valor / 100.0
    } else {
        l.valor
    }
}

fn px_dim(d: Dimension, base: f32) -> Option<f32> {
    match d {
        Dimension::Auto => None,
        Dimension::Largo(l) => Some(px_largo(l, base)),
    }
}

fn ancho_borde(e: &Estilo, i: usize) -> f32 {
    if e.border_style[i] == EstiloBorde::None {
        0.0
    } else {
        e.border_width[i].max(0.0)
    }
}

fn line_h_para(estilo: &Estilo, asc: f32, desc: f32) -> f32 {
    let normal = (asc + desc).max(estilo.font_size * 1.2).max(1.0);
    match estilo.line_height {
        Some(m) if m > 0.0 => (estilo.font_size * m).max(asc + desc).max(1.0),
        _ => normal,
    }
}

/// Parte un texto en lineas logicas colapsando espacios segun `white-space`.
fn lineas_de_texto(texto: &str, white_space: EspacioBlanco) -> Vec<String> {
    let colapsa = !matches!(white_space, EspacioBlanco::Pre | EspacioBlanco::PreWrap);
    let mut lineas: Vec<String> = Vec::new();
    let mut actual = String::new();
    let mut pendiente_espacio = false;
    for c in texto.chars() {
        if c == '\r' {
            continue;
        }
        if c == '\n' {
            if pendiente_espacio {
                actual.push(' ');
                pendiente_espacio = false;
            }
            lineas.push(std::mem::take(&mut actual));
            continue;
        }
        if colapsa && c.is_whitespace() {
            if !actual.is_empty() {
                pendiente_espacio = true;
            }
            continue;
        }
        if colapsa {
            if pendiente_espacio {
                actual.push(' ');
                pendiente_espacio = false;
            }
            actual.push(c);
        } else if c == '\t' {
            actual.push_str("    ");
        } else {
            actual.push(c);
        }
    }
    lineas.push(actual);
    lineas
}

/// Ancho intrinseco (max-content) del contenido de un elemento.
fn ancho_intrinseco(handle: &Handle, estilo: &Estilo, base_w: f32, vista: &Vista) -> f32 {
    let mut max_linea = 0.0f32;
    let mut linea = 0.0f32;
    for child in dom::hijos(handle) {
        match &child.data {
            NodeData::Text { contents } => {
                let texto = contents.borrow().to_string();
                let lineas = lineas_de_texto(&texto, estilo.white_space);
                for (i, l) in lineas.iter().enumerate() {
                    if i > 0 {
                        max_linea = max_linea.max(linea);
                        linea = 0.0;
                    }
                    if !l.is_empty() {
                        linea += ancho_texto(l, estilo);
                    }
                }
            }
            NodeData::Element { .. } => {
                let Some(es) = vista.estilo(&child) else { continue };
                if es.display == Display::None {
                    continue;
                }
                if dom::nombre(&child).as_deref() == Some("br") {
                    max_linea = max_linea.max(linea);
                    linea = 0.0;
                    continue;
                }
                let pl = px_largo(es.padding[3], base_w).max(0.0);
                let pr = px_largo(es.padding[1], base_w).max(0.0);
                let bl = ancho_borde(es, 3);
                let br = ancho_borde(es, 1);
                let ml = px_dim(es.margin[3], base_w).unwrap_or(0.0);
                let mr = px_dim(es.margin[1], base_w).unwrap_or(0.0);
                let extra = pl + pr + bl + br + ml + mr;
                match es.display {
                    Display::Block | Display::ListItem => {
                        max_linea = max_linea.max(linea);
                        linea = 0.0;
                        let w = match px_dim(es.width, base_w) {
                            Some(w) => {
                                if es.box_sizing == BoxSizing::BorderBox {
                                    (w - (pl + pr + bl + br)).max(0.0)
                                } else {
                                    w.max(0.0)
                                }
                            }
                            None => ancho_intrinseco(&child, es, base_w, vista),
                        };
                        max_linea = max_linea.max(w + extra);
                    }
                    Display::InlineBlock => {
                        let w = match px_dim(es.width, base_w) {
                            Some(w) => {
                                if es.box_sizing == BoxSizing::BorderBox {
                                    (w - (pl + pr + bl + br)).max(0.0)
                                } else {
                                    w.max(0.0)
                                }
                            }
                            None => ancho_intrinseco(&child, es, base_w, vista),
                        };
                        linea += w + extra;
                    }
                    _ => {
                        linea += ancho_intrinseco(&child, es, base_w, vista);
                    }
                }
            }
            _ => {}
        }
    }
    max_linea.max(linea)
}

fn crear_token(
    tipo: TipoToken,
    texto: String,
    estilo: &Estilo,
    opacidad: f32,
) -> TokenInline {
    let (asc, desc) = metricas_texto(estilo);
    let line_h = line_h_para(estilo, asc, desc);
    let ancho = if texto.is_empty() { 0.0 } else { ancho_texto(&texto, estilo) };
    TokenInline { tipo, texto, estilo: estilo.clone(), opacidad: opacidad.clamp(0.0, 1.0), ancho, asc, desc, line_h }
}

#[derive(Debug, Clone)]
enum TipoToken {
    Palabra,
    Espacio,
    Salto,
    Caja(Box<Caja>),
}

#[derive(Debug, Clone)]
struct TokenInline {
    tipo: TipoToken,
    texto: String,
    estilo: Estilo,
    opacidad: f32,
    ancho: f32,
    asc: f32,
    desc: f32,
    line_h: f32,
}

fn agregar_texto_tokens(
    texto: &str,
    estilo: &Estilo,
    opacidad: f32,
    tokens: &mut Vec<TokenInline>,
) {
    let mut palabra = String::new();
    let flush_palabra = |palabra: &mut String, tokens: &mut Vec<TokenInline>| {
        if !palabra.is_empty() {
            let t = std::mem::take(palabra);
            tokens.push(crear_token(TipoToken::Palabra, t, estilo, opacidad));
        }
    };
    let push_espacio = |tokens: &mut Vec<TokenInline>| {
        if tokens.is_empty() {
            return;
        }
        if matches!(
            tokens.last().map(|t| &t.tipo),
            Some(TipoToken::Espacio) | Some(TipoToken::Salto)
        ) {
            return;
        }
        tokens.push(crear_token(TipoToken::Espacio, " ".to_string(), estilo, opacidad));
    };

    for c in texto.chars() {
        match estilo.white_space {
            EspacioBlanco::Pre | EspacioBlanco::PreWrap => {
                if c == '\r' {
                    continue;
                }
                if c == '\n' {
                    flush_palabra(&mut palabra, tokens);
                    tokens.push(crear_token(TipoToken::Salto, "\n".to_string(), estilo, opacidad));
                } else if c == ' ' || c == '\t' {
                    flush_palabra(&mut palabra, tokens);
                    let n = if c == '\t' { 4 } else { 1 };
                    for _ in 0..n {
                        tokens.push(crear_token(
                            TipoToken::Espacio,
                            " ".to_string(),
                            estilo,
                            opacidad,
                        ));
                    }
                } else {
                    palabra.push(c);
                }
            }
            EspacioBlanco::PreLine => {
                if c == '\r' {
                    continue;
                }
                if c == '\n' {
                    flush_palabra(&mut palabra, tokens);
                    while matches!(tokens.last().map(|t| &t.tipo), Some(TipoToken::Espacio)) {
                        tokens.pop();
                    }
                    tokens.push(crear_token(TipoToken::Salto, "\n".to_string(), estilo, opacidad));
                } else if c.is_whitespace() {
                    flush_palabra(&mut palabra, tokens);
                    push_espacio(tokens);
                } else {
                    palabra.push(c);
                }
            }
            EspacioBlanco::Normal | EspacioBlanco::Nowrap => {
                if c.is_whitespace() {
                    flush_palabra(&mut palabra, tokens);
                    push_espacio(tokens);
                } else {
                    palabra.push(c);
                }
            }
        }
    }
    flush_palabra(&mut palabra, tokens);
}

/// Agrega al flujo inline los nodos de un elemento inline (o inline-block / br).
fn recoger_inline(
    handle: &Handle,
    estilo: &Estilo,
    base_w: f32,
    base_h: Option<f32>,
    opacidad_padre: f32,
    vista: &Vista,
    tokens: &mut Vec<TokenInline>,
) {
    if estilo.display == Display::None {
        return;
    }
    if estilo.display == Display::InlineBlock {
        let caja = layout_caja(handle, estilo, base_w, base_h, 0.0, 0.0, vista, opacidad_padre, true);
        let op = (opacidad_padre * estilo.opacidad).clamp(0.0, 1.0);
        let ancho_total = (caja.x + caja.ancho + caja.margen[1]).max(0.0);
        let alto_total = (caja.y + caja.alto + caja.margen[2]).max(0.0);
        tokens.push(TokenInline {
            tipo: TipoToken::Caja(Box::new(caja)),
            texto: String::new(),
            estilo: estilo.clone(),
            opacidad: op,
            ancho: ancho_total,
            asc: alto_total,
            desc: 0.0,
            line_h: alto_total.max(1.0),
        });
        return;
    }
    let op_self = (opacidad_padre * estilo.opacidad).clamp(0.0, 1.0);
    if dom::nombre(handle).as_deref() == Some("br") {
        tokens.push(crear_token(TipoToken::Salto, "\n".to_string(), estilo, op_self));
        return;
    }
    for child in dom::hijos(handle) {
        match &child.data {
            NodeData::Text { contents } => {
                let texto = contents.borrow().to_string();
                agregar_texto_tokens(&texto, estilo, op_self, tokens);
            }
            NodeData::Element { .. } => {
                let Some(e) = vista.estilo(&child) else { continue };
                if e.display == Display::None {
                    continue;
                }
                recoger_inline(&child, e, base_w, base_h, op_self, vista, tokens);
            }
            _ => {}
        }
    }
}

/// Coloca una lista de tokens inline en lineas y genera el contenido pintable.
fn maquetar_inline(
    tokens: &mut Vec<TokenInline>,
    ancho_disponible: f32,
    origen_x: f32,
    origen_y: f32,
    alineacion: Alineacion,
    estilo_bloque: &Estilo,
    salida: &mut Vec<Contenido>,
) -> f32 {
    let ancho_disponible = ancho_disponible.max(0.0);
    let mut lineas: Vec<(Vec<TokenInline>, bool)> = Vec::new();
    let mut actual: Vec<TokenInline> = Vec::new();
    let mut ancho_actual = 0.0f32;

    for tok in tokens.drain(..) {
        match &tok.tipo {
            TipoToken::Salto => {
                lineas.push((std::mem::take(&mut actual), true));
                ancho_actual = 0.0;
            }
            TipoToken::Espacio => {
                // Los espacios al principio de linea se colapsan a nada.
                if actual.is_empty() {
                    continue;
                }
                ancho_actual += tok.ancho;
                actual.push(tok);
            }
            TipoToken::Palabra | TipoToken::Caja(_) => {
                let no_cortar = matches!(tok.estilo.white_space, EspacioBlanco::Nowrap | EspacioBlanco::Pre);
                if !actual.is_empty() && !no_cortar && ancho_actual + tok.ancho > ancho_disponible + 0.01 {
                    while matches!(actual.last().map(|t| &t.tipo), Some(TipoToken::Espacio)) {
                        actual.pop();
                    }
                    lineas.push((std::mem::take(&mut actual), false));
                    ancho_actual = 0.0;
                }
                ancho_actual += tok.ancho;
                actual.push(tok);
            }
        }
    }
    if !actual.is_empty() {
        lineas.push((actual, false));
    }

    let mut y = origen_y;
    for (mut toks, forzada) in lineas {
        while matches!(toks.last().map(|t| &t.tipo), Some(TipoToken::Espacio)) {
            toks.pop();
        }
        if toks.is_empty() {
            if forzada {
                let (asc, desc) = metricas_texto(estilo_bloque);
                y += line_h_para(estilo_bloque, asc, desc);
            }
            continue;
        }

        let mut asc = 0.0f32;
        let mut desc = 0.0f32;
        let mut line_h = 0.0f32;
        let mut ancho_linea = 0.0f32;
        for t in &toks {
            asc = asc.max(t.asc);
            desc = desc.max(t.desc);
            line_h = line_h.max(t.line_h);
            ancho_linea += t.ancho;
        }
        line_h = line_h.max(asc + desc).max(1.0);
        let libre = (ancho_disponible - ancho_linea).max(0.0);
        let start_x = match alineacion {
            Alineacion::Centro => origen_x + libre / 2.0,
            Alineacion::Derecha => origen_x + libre,
            _ => origen_x,
        };
        let baseline = y + (line_h - (asc + desc)).max(0.0) / 2.0 + asc;

        let mut pen_x = start_x;
        let mut i = 0;
        while i < toks.len() {
            match &toks[i].tipo {
                TipoToken::Caja(caja_ref) => {
                    let mut caja = (**caja_ref).clone();
                    caja.trasladar(pen_x, y);
                    let avance = toks[i].ancho;
                    salida.push(Contenido::Caja(caja));
                    pen_x += avance;
                    i += 1;
                }
                TipoToken::Palabra | TipoToken::Espacio | TipoToken::Salto => {
                    let estilo_g = toks[i].estilo.clone();
                    let op_g = toks[i].opacidad;
                    let x_g = pen_x;
                    let mut texto = String::new();
                    let mut ancho_g = 0.0f32;
                    while i < toks.len() {
                        if !matches!(
                            &toks[i].tipo,
                            TipoToken::Palabra | TipoToken::Espacio | TipoToken::Salto
                        ) {
                            break;
                        }
                        if toks[i].estilo != estilo_g || (toks[i].opacidad - op_g).abs() > 1e-6 {
                            break;
                        }
                        texto.push_str(&toks[i].texto);
                        ancho_g += toks[i].ancho;
                        pen_x += toks[i].ancho;
                        i += 1;
                    }
                    salida.push(Contenido::Texto(TextoPintado {
                        texto,
                        x: x_g,
                        line_top: y,
                        line_h,
                        baseline,
                        ancho: ancho_g,
                        estilo: estilo_g,
                        opacidad: op_g,
                    }));
                }
            }
        }
        y += line_h;
    }
    y - origen_y
}

#[allow(clippy::too_many_arguments)]
fn layout_caja(
    handle: &Handle,
    estilo: &Estilo,
    base_w: f32,
    base_h: Option<f32>,
    x0: f32,
    y0: f32,
    vista: &Vista,
    opacidad_padre: f32,
    es_inline_block: bool,
) -> Caja {
    let border_box = estilo.box_sizing == BoxSizing::BorderBox;

    let pl = px_largo(estilo.padding[3], base_w).max(0.0);
    let pr = px_largo(estilo.padding[1], base_w).max(0.0);
    let pt = px_largo(estilo.padding[0], base_w).max(0.0);
    let pb = px_largo(estilo.padding[2], base_w).max(0.0);
    let bl = ancho_borde(estilo, 3);
    let br = ancho_borde(estilo, 1);
    let bt = ancho_borde(estilo, 0);
    let bb = ancho_borde(estilo, 2);
    let extra_w = pl + pr + bl + br;
    let extra_h = pt + pb + bt + bb;

    let ml_auto = matches!(estilo.margin[3], Dimension::Auto);
    let mr_auto = matches!(estilo.margin[1], Dimension::Auto);
    let mut ml = px_dim(estilo.margin[3], base_w).unwrap_or(0.0);
    let mut mr = px_dim(estilo.margin[1], base_w).unwrap_or(0.0);
    let mt = px_dim(estilo.margin[0], base_w).unwrap_or(0.0);
    let mb = px_dim(estilo.margin[2], base_w).unwrap_or(0.0);

    // ---- ancho de contenido ----
    let width_explicito = px_dim(estilo.width, base_w);
    let mut ancho_explicito = false;
    let mut contenido_w: f32;
    if es_inline_block && width_explicito.is_none() {
        let natural = ancho_intrinseco(handle, estilo, base_w, vista);
        let disponible = (base_w - ml - mr - extra_w).max(0.0);
        contenido_w = natural.clamp(0.0, disponible);
    } else if let Some(w) = width_explicito {
        ancho_explicito = true;
        contenido_w = if border_box { (w - extra_w).max(0.0) } else { w.max(0.0) };
    } else {
        contenido_w = (base_w - ml - mr - extra_w).max(0.0);
    }
    if let Some(mw) = px_dim(estilo.min_width, base_w) {
        let mw = if border_box { (mw - extra_w).max(0.0) } else { mw.max(0.0) };
        if contenido_w < mw {
            contenido_w = mw;
            ancho_explicito = true;
        }
    }
    if let Some(xw) = px_dim(estilo.max_width, base_w) {
        let xw = if border_box { (xw - extra_w).max(0.0) } else { xw.max(0.0) };
        if contenido_w > xw {
            contenido_w = xw;
            ancho_explicito = true;
        }
    }
    if !es_inline_block && ancho_explicito && (ml_auto || mr_auto) {
        let outer = contenido_w + extra_w;
        let disponible = (base_w - outer - (if ml_auto { 0.0 } else { ml }) - (if mr_auto { 0.0 } else { mr })).max(0.0);
        match (ml_auto, mr_auto) {
            (true, true) => {
                ml = disponible / 2.0;
                mr = disponible / 2.0;
            }
            (true, false) => ml = disponible,
            (false, true) => mr = disponible,
            _ => {}
        }
    } else if !es_inline_block && !ancho_explicito {
        if ml_auto {
            ml = 0.0;
        }
        if mr_auto {
            mr = 0.0;
        }
    }

    // ---- alto explicito (antes de hijos; los % dependen de base_h) ----
    let resolver_h = |d: Dimension| -> Option<f32> {
        match d {
            Dimension::Auto => None,
            Dimension::Largo(l) => {
                if l.unidad == UnidadLargo::Pct {
                    base_h.map(|bh| bh * l.valor / 100.0)
                } else {
                    Some(l.valor)
                }
            }
        }
    };
    let height_explicito = resolver_h(estilo.height);
    let a_caja_h = |h: f32| -> f32 { if border_box { (h - extra_h).max(0.0) } else { h.max(0.0) } };
    let mut contenido_h_fijo = height_explicito.map(a_caja_h);
    let min_h = resolver_h(estilo.min_height).map(a_caja_h);
    let max_h = resolver_h(estilo.max_height).map(a_caja_h);
    if let Some(h) = &mut contenido_h_fijo {
        if let Some(m) = min_h {
            if *h < m {
                *h = m;
            }
        }
        if let Some(x) = max_h {
            if *h > x {
                *h = x;
            }
        }
    }

    let opacidad = (opacidad_padre * estilo.opacidad).clamp(0.0, 1.0);
    let x = x0 + ml;
    let y = y0 + mt;
    let cx = x + bl + pl;
    let cy = y + bt + pt;

    // ---- hijos ----
    let mut contenido_hijos: Vec<Contenido> = Vec::new();
    let mut tokens: Vec<TokenInline> = Vec::new();
    let mut cursor_y = 0.0f32;
    let mut margen_prev_bottom: Option<f32> = None;

    for child in dom::hijos(handle) {
        match &child.data {
            NodeData::Text { contents } => {
                let texto = contents.borrow().to_string();
                agregar_texto_tokens(&texto, estilo, opacidad, &mut tokens);
            }
            NodeData::Element { .. } => {
                let Some(e_est) = vista.estilo(&child) else { continue };
                if e_est.display == Display::None {
                    continue;
                }
                match e_est.display {
                    Display::Block | Display::ListItem => {
                        if !tokens.is_empty() {
                            let alto_lineas = maquetar_inline(
                                &mut tokens,
                                contenido_w,
                                cx,
                                cy + cursor_y,
                                estilo.text_align,
                                estilo,
                                &mut contenido_hijos,
                            );
                            cursor_y += alto_lineas;
                        }
                        let mut hijo = layout_caja(
                            &child,
                            e_est,
                            contenido_w,
                            contenido_h_fijo,
                            cx,
                            0.0,
                            vista,
                            opacidad,
                            false,
                        );
                        let gap = match margen_prev_bottom {
                            Some(pb_prev) => pb_prev.max(hijo.margen[0]),
                            None => hijo.margen[0],
                        };
                        let objetivo_y = cy + cursor_y + gap;
                        hijo.trasladar(0.0, objetivo_y - hijo.y);
                        cursor_y = (objetivo_y - cy) + hijo.alto;
                        margen_prev_bottom = Some(hijo.margen[2]);
                        contenido_hijos.push(Contenido::Caja(hijo));
                    }
                    Display::Inline | Display::InlineBlock => {
                        recoger_inline(
                            &child,
                            e_est,
                            contenido_w,
                            contenido_h_fijo,
                            opacidad,
                            vista,
                            &mut tokens,
                        );
                    }
                    Display::None => {}
                }
            }
            _ => {}
        }
    }
    if !tokens.is_empty() {
        let alto_lineas = maquetar_inline(
            &mut tokens,
            contenido_w,
            cx,
            cy + cursor_y,
            estilo.text_align,
            estilo,
            &mut contenido_hijos,
        );
        cursor_y += alto_lineas;
    }

    let mut contenido_h = contenido_h_fijo.unwrap_or(cursor_y.max(0.0));
    if let Some(m) = min_h {
        contenido_h = contenido_h.max(m);
    }
    if let Some(x) = max_h {
        contenido_h = contenido_h.min(x);
    }
    contenido_h = contenido_h.max(0.0);
    let ancho = contenido_w + extra_w;
    let alto = contenido_h + extra_h;

    let bordes = [
        BordeLado { ancho: bt, color: estilo.border_color[0], estilo: estilo.border_style[0] },
        BordeLado { ancho: br, color: estilo.border_color[1], estilo: estilo.border_style[1] },
        BordeLado { ancho: bb, color: estilo.border_color[2], estilo: estilo.border_style[2] },
        BordeLado { ancho: bl, color: estilo.border_color[3], estilo: estilo.border_style[3] },
    ];

    Caja {
        x,
        y,
        ancho,
        alto,
        margen: [mt, mr, mb, ml],
        radio: estilo.border_radius[0],
        fondo: estilo.fondo,
        bordes,
        opacidad,
        contenido: contenido_hijos,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::estilos_documento;

    fn construir_html(html: &str, w: u32, h: u32) -> (Handle, Caja) {
        let doc = dom::parsear(html);
        let estilos = estilos_documento(&doc, w as f32, h as f32);
        let caja = construir(&doc, &estilos, w as f32, h as f32).unwrap();
        (doc, caja)
    }

    #[test]
    fn hola_mundo_coloca_el_h1() {
        let html = r#"<!doctype html><html><head><style>
            body { margin: 0; padding: 48px; background-color: #ffffff; color: #111111; font-family: sans-serif; font-size: 36px; }
            h1 { margin: 0; color: #111111; font-size: 48px; }
        </style></head><body><h1>Hola mundo</h1></body></html>"#;
        let (_doc, caja) = construir_html(html, 800, 600);
        let mut cajas = Vec::new();
        caja.recorrer(&mut |c| cajas.push((c.x, c.y, c.ancho, c.alto)));
        // html, body, h1
        assert_eq!(cajas.len(), 3);
        let (bx, by, bw, bh) = cajas[1];
        assert_eq!((bx, by, bw), (0.0, 0.0, 800.0));
        assert!(bh > 100.0);
        let (hx, hy, hw, _hh) = cajas[2];
        assert_eq!(hx, 48.0);
        assert_eq!(hy, 48.0);
        assert_eq!(hw, 704.0);
        let textos = caja.textos();
        assert_eq!(textos.len(), 1);
        assert_eq!(textos[0].texto, "Hola mundo");
        assert_eq!(textos[0].x, 48.0);
        assert_eq!(textos[0].estilo.font_size, 48.0);
        assert_eq!(textos[0].estilo.color, Color::new(17, 17, 17));
    }

    #[test]
    fn cajas_con_tamano_y_margenes() {
        let html = r#"<html><head><style>
            body { margin: 0; padding: 32px; background-color: #f4f4f0; font-size: 20px; }
            h1 { margin: 0 0 24px 0; font-size: 40px; }
            p { margin: 0 0 20px 0; font-size: 20px; }
            .caja-roja { width: 240px; height: 80px; margin: 0 0 16px 0; padding: 12px; background-color: #d64545; }
            .caja-azul { width: 360px; height: 100px; margin: 0 0 16px 0; padding: 12px; background-color: #2d6cb5; }
            .caja-verde { width: 160px; height: 60px; padding: 12px; background-color: #2e8b57; }
        </style></head><body><h1>Estilos de Terbrowser</h1><p>Texto normal para comprobar tipografia y color.</p><div class="caja-roja">Caja roja</div><div class="caja-azul">Caja azul mas ancha</div><div class="caja-verde">Verde</div></body></html>"#;
        let (_doc, caja) = construir_html(html, 800, 600);
        let mut cajas = Vec::new();
        caja.recorrer(&mut |c| cajas.push(c.clone()));
        // html, body, h1, p, roja, azul, verde
        assert_eq!(cajas.len(), 7);
        let h1 = &cajas[2];
        let p = &cajas[3];
        let roja = &cajas[4];
        let azul = &cajas[5];
        let verde = &cajas[6];
        assert_eq!(h1.x, 32.0);
        assert_eq!(h1.y, 32.0);
        assert!((p.y - (h1.y + h1.alto + 24.0)).abs() < 0.01);
        assert!((roja.x - 32.0).abs() < 0.01);
        assert_eq!(roja.ancho, 264.0);
        assert_eq!(roja.alto, 104.0);
        assert_eq!(azul.ancho, 384.0);
        assert_eq!(azul.alto, 124.0);
        assert_eq!(verde.ancho, 184.0);
        assert_eq!(verde.alto, 84.0);
        assert_eq!(roja.fondo, Some(Color::new(214, 69, 69)));
        assert!((azul.y - (roja.y + roja.alto + 16.0)).abs() < 0.01);
        assert!((verde.y - (azul.y + azul.alto + 16.0)).abs() < 0.01);
    }

    #[test]
    fn centrado_y_alineacion() {
        let html = r#"<html><head><style>
            body { margin: 0; padding: 0; }
            .c { width: 200px; margin: 0 auto; text-align: center; }
        </style></head><body><div class="c">hola</div></body></html>"#;
        let (_doc, caja) = construir_html(html, 600, 200);
        let mut cajas = Vec::new();
        caja.recorrer(&mut |c| cajas.push(c.clone()));
        let c = &cajas[2];
        assert!((c.x - 200.0).abs() < 0.01);
        let textos = caja.textos();
        assert_eq!(textos[0].texto, "hola");
        assert!((textos[0].x - (200.0 + (200.0 - textos[0].ancho) / 2.0)).abs() < 0.01);
    }

    #[test]
    fn ajuste_de_linea_y_span() {
        let html = r#"<html><head><style>
            body { margin: 0; font-family: sans-serif; font-size: 20px; }
            .caja { width: 150px; }
            .rojo { color: #ff0000; }
        </style></head><body><div class="caja">uno dos tres cuatro <span class="rojo">cinco</span></div></body></html>"#;
        let (_doc, caja) = construir_html(html, 400, 300);
        let textos = caja.textos();
        assert!(textos.len() >= 3, "deberia partir en varias lineas: {:?}", textos.iter().map(|t| &t.texto).collect::<Vec<_>>());
        let rojo = textos.iter().find(|t| t.texto.contains("cinco")).unwrap();
        assert_eq!(rojo.estilo.color, Color::new(255, 0, 0));
        let ys: Vec<f32> = textos.iter().map(|t| t.line_top).collect();
        assert!(ys.windows(2).all(|w| w[1] >= w[0]));
    }

    #[test]
    fn salto_br_y_pre() {
        let html = r#"<html><head><style>body{margin:0}</style></head><body>linea1<br>linea2<pre>a  b
c</pre></body></html>"#;
        let (_doc, caja) = construir_html(html, 400, 300);
        let textos = caja.textos();
        let l1 = textos.iter().find(|t| t.texto == "linea1").unwrap();
        let l2 = textos.iter().find(|t| t.texto == "linea2").unwrap();
        assert!(l2.line_top > l1.line_top);
        let pre_a = textos.iter().find(|t| t.texto.starts_with("a  b")).unwrap();
        let pre_c = textos.iter().find(|t| t.texto == "c").unwrap();
        assert!(pre_c.line_top >= pre_a.line_top + pre_a.line_h - 0.01);
    }

    #[test]
    fn margenes_verticales_colapsan() {
        let html = r#"<html><head><style>
            body { margin: 0 }
            p { margin: 20px 0; height: 10px; }
        </style></head><body><p>a</p><p>b</p></body></html>"#;
        let (_doc, caja) = construir_html(html, 400, 300);
        let mut cajas = Vec::new();
        caja.recorrer(&mut |c| cajas.push(c.clone()));
        let p1 = &cajas[2];
        let p2 = &cajas[3];
        // primera caja: su margen superior se respeta; entre p1 y p2 se colapsa a 20
        assert!((p1.y - 20.0).abs() < 0.01);
        assert!((p2.y - (p1.y + p1.alto + 20.0)).abs() < 0.01);
    }
}
