//! DOM: parseo HTML con html5ever y markup5ever_rcdom.
//!
//! Expone helpers sencillos sobre `Handle` (Rc<Node>) para que el resto del
//! motor (selectores, estilos, layout) no dependa de los detalles de rcdom.

use html5ever::driver::parse_document;
use html5ever::tendril::TendrilSink;
use html5ever::ParseOpts;
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use std::cell::RefCell;

/// Parsea un documento HTML completo y devuelve la raiz `Document` del DOM.
pub fn parsear(html: &str) -> Handle {
    let opts = ParseOpts::default();
    let dom: RcDom = parse_document(RcDom::default(), opts)
        .from_utf8()
        .one(html.as_bytes());
    dom.document
}

/// Devuelve el WeakHandle del padre (rcdom guarda el enlace debil en una Cell).
pub fn padre(n: &Handle) -> Option<Handle> {
    let weak = n.parent.take();
    let res = weak.as_ref().and_then(|w| w.upgrade());
    n.parent.set(weak);
    res
}

/// Hijos actuales de un nodo.
pub fn hijos(n: &Handle) -> Vec<Handle> {
    n.children.borrow().clone()
}

/// True si el nodo es un elemento HTML.
pub fn es_elemento(n: &Handle) -> bool {
    matches!(n.data, NodeData::Element { .. })
}

/// Nombre local del elemento (en minusculas), p. ej. "div", "h1".
pub fn nombre(n: &Handle) -> Option<String> {
    match &n.data {
        NodeData::Element { name, .. } => Some(name.local.to_string()),
        _ => None,
    }
}

/// Atributo por nombre (sin espacio de nombres). Compara en minusculas.
pub fn atributo(n: &Handle, buscado: &str) -> Option<String> {
    match &n.data {
        NodeData::Element { attrs, .. } => {
            let attrs = attrs.borrow();
            for a in attrs.iter() {
                if a.name.local.to_string().eq_ignore_ascii_case(buscado) {
                    return Some(a.value.to_string());
                }
            }
            None
        }
        _ => None,
    }
}

/// Lista de atributos (nombre local, valor).
pub fn atributos(n: &Handle) -> Vec<(String, String)> {
    match &n.data {
        NodeData::Element { attrs, .. } => {
            let attrs = attrs.borrow();
            attrs
                .iter()
                .map(|a| (a.name.local.to_string(), a.value.to_string()))
                .collect()
        }
        _ => Vec::new(),
    }
}

/// Contenido de un nodo de texto.
pub fn texto(n: &Handle) -> Option<String> {
    match &n.data {
        NodeData::Text { contents } => Some(contents.borrow().to_string()),
        _ => None,
    }
}

/// Cambia el texto de un nodo de texto (lo usa style para normalizar espacios).
pub fn poner_texto(n: &Handle, nuevo: &str) {
    if let NodeData::Text { contents } = &n.data {
        *contents.borrow_mut() = nuevo.into();
    }
}

/// Busca el primer elemento con ese nombre local (recorrido en profundidad).
pub fn buscar(raiz: &Handle, tag: &str) -> Option<Handle> {
    if nombre(raiz).map(|n| n.eq_ignore_ascii_case(tag)).unwrap_or(false) {
        return Some(raiz.clone());
    }
    for h in hijos(raiz) {
        if let Some(encontrado) = buscar(&h, tag) {
            return Some(encontrado);
        }
    }
    None
}

/// Recorre todos los elementos del documento en orden de arbol, llamando a `f`.
pub fn recorrer_elementos<F: FnMut(&Handle)>(raiz: &Handle, f: &mut F) {
    if es_elemento(raiz) {
        f(raiz);
    }
    for h in hijos(raiz) {
        recorrer_elementos(&h, f);
    }
}

/// Extrae el texto plano concatenado del subarbol (sin etiquetas).
pub fn texto_plano(raiz: &Handle) -> String {
    let mut out = String::new();
    fn rec(n: &Handle, out: &mut String) {
        if let Some(t) = texto(n) {
            out.push_str(&t);
        }
        for h in hijos(n) {
            rec(&h, out);
        }
    }
    rec(raiz, &mut out);
    out
}

/// Crea un nodo de texto nuevo (utilidad para tests).
pub fn nodo_texto(t: &str) -> Handle {
    markup5ever_rcdom::Node::new(NodeData::Text {
        contents: RefCell::new(t.into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsea_hola() {
        let doc = parsear("<html><body><h1>Hola mundo</h1></body></html>");
        let h1 = buscar(&doc, "h1").expect("h1");
        assert_eq!(nombre(&h1).as_deref(), Some("h1"));
        assert_eq!(texto_plano(&h1), "Hola mundo");
    }

    #[test]
    fn lee_atributos() {
        let doc = parsear("<div class=\"caja roja\" id=\"x\">a</div>");
        let div = buscar(&doc, "div").unwrap();
        assert_eq!(atributo(&div, "class").as_deref(), Some("caja roja"));
        assert_eq!(atributo(&div, "id").as_deref(), Some("x"));
        assert!(atributo(&div, "style").is_none());
    }

    #[test]
    fn html_implicito() {
        // HTML sin <html>/<body> explicitos: html5ever los sintetiza igual.
        let doc = parsear("<h1>Hola</h1>");
        assert!(buscar(&doc, "body").is_some());
        assert!(buscar(&doc, "h1").is_some());
    }
}
