//! Selectores CSS con la libreria `selectors` adaptada al DOM de rcdom.
//!
//! Implementa `SelectorImpl` y `Parser` (parseo) y `Element` (casado) sobre
//! `markup5ever_rcdom::Handle`. Soporta etiquetas, clases, id, atributos,
//! combinadores (descendiente, `>`, `+`, `~`), `:root`, `:empty`, `:nth-child`,
//! `:not()`, `:first-child`, etc. (lo que trae `selectors` de fabrica).

use cssparser::{CowRcStr, ParseError as CssError, Parser as CssParser, ToCss};
use markup5ever_rcdom::{Handle, NodeData};
use precomputed_hash::PrecomputedHash;
use selectors::attr::{AttrSelectorOperation, CaseSensitivity, NamespaceConstraint};
use selectors::bloom::BloomFilter;
use selectors::context::{
    MatchingContext, MatchingForInvalidation, MatchingMode, NeedsSelectorFlags, QuirksMode,
    SelectorCaches,
};
use selectors::matching::{matches_selector, ElementSelectorFlags};
use selectors::parser::{
    NonTSPseudoClass, ParseRelative, Parser as SelectorParserT, PseudoElement, SelectorImpl,
    SelectorList, SelectorParseErrorKind,
};
use selectors::{Element, OpaqueElement};
use std::borrow::Borrow;
use std::fmt;

use crate::dom;

/// Texto atomico (nombre, clase, id, valor) con hash precalculable.
#[derive(Clone, Debug, Eq, PartialEq, Hash, Default)]
pub struct Atom(pub String);

impl Atom {
    pub fn como_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Atom {
    fn from(s: &str) -> Self {
        Atom(s.to_string())
    }
}

impl From<String> for Atom {
    fn from(s: String) -> Self {
        Atom(s)
    }
}

impl AsRef<str> for Atom {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for Atom {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl PrecomputedHash for Atom {
    fn precomputed_hash(&self) -> u32 {
        // FNV-1a de 32 bits: barato y suficiente para el filtro bloom.
        let mut h: u32 = 0x811c_9dc5;
        for b in self.0.as_bytes() {
            h ^= *b as u32;
            h = h.wrapping_mul(0x0100_0193);
        }
        h
    }
}

impl ToCss for Atom {
    fn to_css<W: fmt::Write>(&self, dest: &mut W) -> fmt::Result {
        cssparser::serialize_identifier(&self.0, dest)
    }
}

/// Pseudo-clases de estado (no estructurales). En una foto estatica solo
/// `:link` / `:any-link` pueden casar; el resto siempre es falso.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PseudoClase {
    Hover,
    Active,
    Focus,
    FocusVisible,
    FocusWithin,
    Visited,
    Link,
    AnyLink,
    Target,
    Checked,
    Disabled,
    Enabled,
    Indeterminate,
    PlaceholderShown,
    ReadOnly,
    ReadWrite,
    Required,
    Optional,
    Valid,
    Invalid,
    Default,
    Defined,
    Fullscreen,
}

impl PseudoClase {
    pub fn desde_texto(s: &str) -> Option<Self> {
        Some(match s.to_ascii_lowercase().as_str() {
            "hover" => PseudoClase::Hover,
            "active" => PseudoClase::Active,
            "focus" => PseudoClase::Focus,
            "focus-visible" => PseudoClase::FocusVisible,
            "focus-within" => PseudoClase::FocusWithin,
            "visited" => PseudoClase::Visited,
            "link" => PseudoClase::Link,
            "any-link" => PseudoClase::AnyLink,
            "target" => PseudoClase::Target,
            "checked" => PseudoClase::Checked,
            "disabled" => PseudoClase::Disabled,
            "enabled" => PseudoClase::Enabled,
            "indeterminate" => PseudoClase::Indeterminate,
            "placeholder-shown" => PseudoClase::PlaceholderShown,
            "read-only" => PseudoClase::ReadOnly,
            "read-write" => PseudoClase::ReadWrite,
            "required" => PseudoClase::Required,
            "optional" => PseudoClase::Optional,
            "valid" => PseudoClase::Valid,
            "invalid" => PseudoClase::Invalid,
            "default" => PseudoClase::Default,
            "defined" => PseudoClase::Defined,
            "fullscreen" => PseudoClase::Fullscreen,
            _ => return None,
        })
    }

    fn nombre(&self) -> &'static str {
        match self {
            PseudoClase::Hover => "hover",
            PseudoClase::Active => "active",
            PseudoClase::Focus => "focus",
            PseudoClase::FocusVisible => "focus-visible",
            PseudoClase::FocusWithin => "focus-within",
            PseudoClase::Visited => "visited",
            PseudoClase::Link => "link",
            PseudoClase::AnyLink => "any-link",
            PseudoClase::Target => "target",
            PseudoClase::Checked => "checked",
            PseudoClase::Disabled => "disabled",
            PseudoClase::Enabled => "enabled",
            PseudoClase::Indeterminate => "indeterminate",
            PseudoClase::PlaceholderShown => "placeholder-shown",
            PseudoClase::ReadOnly => "read-only",
            PseudoClase::ReadWrite => "read-write",
            PseudoClase::Required => "required",
            PseudoClase::Optional => "optional",
            PseudoClase::Valid => "valid",
            PseudoClase::Invalid => "invalid",
            PseudoClase::Default => "default",
            PseudoClase::Defined => "defined",
            PseudoClase::Fullscreen => "fullscreen",
        }
    }
}

impl ToCss for PseudoClase {
    fn to_css<W: fmt::Write>(&self, dest: &mut W) -> fmt::Result {
        dest.write_str(":")?;
        dest.write_str(self.nombre())
    }
}

impl NonTSPseudoClass for PseudoClase {
    fn is_active_or_hover(&self) -> bool {
        matches!(self, PseudoClase::Active | PseudoClase::Hover)
    }
    fn is_user_action_state(&self) -> bool {
        matches!(
            self,
            PseudoClase::Hover | PseudoClase::Active | PseudoClase::Focus | PseudoClase::FocusVisible | PseudoClase::FocusWithin
        )
    }
}

/// Pseudo-elementos reconocidos (no se dibujan todavia: el casado es falso).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PseudoElemento {
    Before,
    After,
    FirstLine,
    FirstLetter,
    Marker,
    Selection,
    Placeholder,
}

impl PseudoElement for PseudoElemento {}

impl ToCss for PseudoElemento {
    fn to_css<W: fmt::Write>(&self, dest: &mut W) -> fmt::Result {
        dest.write_str("::")?;
        dest.write_str(match self {
            PseudoElemento::Before => "before",
            PseudoElemento::After => "after",
            PseudoElemento::FirstLine => "first-line",
            PseudoElemento::FirstLetter => "first-letter",
            PseudoElemento::Marker => "marker",
            PseudoElemento::Selection => "selection",
            PseudoElemento::Placeholder => "placeholder",
        })
    }
}

/// Implementacion de `SelectorImpl` para nuestro motor.
#[derive(Clone, Debug)]
pub struct MotorSelectors;

impl SelectorImpl for MotorSelectors {
    type ExtraMatchingData<'a> = std::marker::PhantomData<&'a ()>;
    type AttrValue = Atom;
    type Identifier = Atom;
    type LocalName = Atom;
    type NamespaceUrl = Atom;
    type NamespacePrefix = Atom;
    type BorrowedLocalName = str;
    type BorrowedNamespaceUrl = str;
    type NonTSPseudoClass = PseudoClase;
    type PseudoElement = PseudoElemento;
}

/// Parseo de selectores CSS sobre cssparser.
pub struct MotorParser;

impl<'i> SelectorParserT<'i> for MotorParser {
    type Impl = MotorSelectors;
    type Error = SelectorParseErrorKind;

    fn parse_non_ts_pseudo_class(
        &self,
        name: CowRcStr<'i>,
    ) -> Result<PseudoClase, CssError<SelectorParseErrorKind>> {
        PseudoClase::desde_texto(&name).ok_or_else(|| {
            CssError::custom(SelectorParseErrorKind::UnsupportedPseudoClassOrElement)
        })
    }

    fn parse_pseudo_element(
        &self,
        name: CowRcStr<'i>,
    ) -> Result<PseudoElemento, CssError<SelectorParseErrorKind>> {
        Ok(match name.to_ascii_lowercase().as_str() {
            "before" => PseudoElemento::Before,
            "after" => PseudoElemento::After,
            "first-line" => PseudoElemento::FirstLine,
            "first-letter" => PseudoElemento::FirstLetter,
            "marker" => PseudoElemento::Marker,
            "selection" => PseudoElemento::Selection,
            "placeholder" => PseudoElemento::Placeholder,
            _ => return Err(CssError::custom(SelectorParseErrorKind::UnsupportedPseudoClassOrElement)),
        })
    }
}

/// Lista de selectores ya parseada.
pub type ListaSelector = SelectorList<MotorSelectors>;

/// Parsea una lista de selectores CSS (p. ej. "h1, .caja > p").
pub fn parsear_lista(texto: &str) -> Result<ListaSelector, String> {
    let mut input = CssParser::new(texto);
    ListaSelector::parse(&MotorParser, &mut input, ParseRelative::No)
        .map_err(|e| format!("selector invalido '{}': {:?}", texto.trim(), e.kind))
}

/// Elemento DOM listo para casar selectores.
#[derive(Clone, Debug)]
pub struct Elem {
    pub handle: Handle,
}

impl Elem {
    pub fn nuevo(handle: Handle) -> Self {
        Self { handle }
    }

    fn es_html(&self) -> bool {
        match &self.handle.data {
            NodeData::Element { name, .. } => {
                // html5ever en minusculas: todo elemento en documento HTML es HTML.
                name.ns.as_ref() == "http://www.w3.org/1999/xhtml"
            }
            _ => false,
        }
    }

    fn attr(&self, nombre: &str) -> Option<String> {
        match &self.handle.data {
            NodeData::Element { attrs, .. } => {
                let attrs = attrs.borrow();
                attrs
                    .iter()
                    .find(|a| a.name.local.to_string().eq_ignore_ascii_case(nombre))
                    .map(|a| a.value.to_string())
            }
            _ => None,
        }
    }
}

impl Element for Elem {
    type Impl = MotorSelectors;

    fn opaque(&self) -> OpaqueElement {
        OpaqueElement::new(&*self.handle)
    }

    fn parent_element(&self) -> Option<Self> {
        let p = dom::padre(&self.handle)?;
        if dom::es_elemento(&p) {
            Some(Elem::nuevo(p))
        } else {
            None
        }
    }

    fn parent_node_is_shadow_root(&self) -> bool {
        false
    }

    fn containing_shadow_host(&self) -> Option<Self> {
        None
    }

    fn is_pseudo_element(&self) -> bool {
        false
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        let p = dom::padre(&self.handle)?;
        let hijos = dom::hijos(&p);
        let mut anterior: Option<Handle> = None;
        for h in hijos {
            if std::rc::Rc::ptr_eq(&h, &self.handle) {
                return anterior.map(Elem::nuevo);
            }
            if dom::es_elemento(&h) {
                anterior = Some(h);
            }
        }
        None
    }

    fn next_sibling_element(&self) -> Option<Self> {
        let p = dom::padre(&self.handle)?;
        let hijos = dom::hijos(&p);
        let mut visto = false;
        for h in hijos {
            if visto && dom::es_elemento(&h) {
                return Some(Elem::nuevo(h));
            }
            if std::rc::Rc::ptr_eq(&h, &self.handle) {
                visto = true;
            }
        }
        None
    }

    fn first_element_child(&self) -> Option<Self> {
        dom::hijos(&self.handle)
            .into_iter()
            .find(dom::es_elemento)
            .map(Elem::nuevo)
    }

    fn is_html_element_in_html_document(&self) -> bool {
        self.es_html()
    }

    fn has_local_name(&self, local_name: &str) -> bool {
        dom::nombre(&self.handle)
            .map(|n| n.eq_ignore_ascii_case(local_name))
            .unwrap_or(false)
    }

    fn has_namespace(&self, ns: &str) -> bool {
        match &self.handle.data {
            NodeData::Element { name, .. } => {
                let n = name.ns.as_ref();
                if ns.is_empty() {
                    n.is_empty() || n == "http://www.w3.org/1999/xhtml"
                } else {
                    n == ns
                }
            }
            _ => false,
        }
    }

    fn is_same_type(&self, other: &Self) -> bool {
        match (&self.handle.data, &other.handle.data) {
            (
                NodeData::Element { name: a, .. },
                NodeData::Element { name: b, .. },
            ) => a.local == b.local && a.ns == b.ns,
            _ => false,
        }
    }

    fn attr_matches(
        &self,
        ns: &NamespaceConstraint<&Atom>,
        local_name: &Atom,
        operation: &AttrSelectorOperation<&Atom>,
    ) -> bool {
        match ns {
            NamespaceConstraint::Specific(u) if !u.como_str().is_empty() => return false,
            _ => {}
        }
        match self.attr(local_name.como_str()) {
            Some(v) => operation.eval_str(&v),
            None => false,
        }
    }

    fn match_non_ts_pseudo_class(
        &self,
        pc: &PseudoClase,
        _context: &mut MatchingContext<MotorSelectors>,
    ) -> bool {
        match pc {
            PseudoClase::Link | PseudoClase::AnyLink => {
                matches!(dom::nombre(&self.handle).as_deref(), Some("a") | Some("area"))
                    && self.attr("href").is_some()
            }
            PseudoClase::Disabled => {
                matches!(
                    dom::nombre(&self.handle).as_deref(),
                    Some("button") | Some("input") | Some("select") | Some("textarea") | Some("option") | Some("optgroup") | Some("fieldset")
                ) && self.attr("disabled").is_some()
            }
            PseudoClase::Enabled => {
                matches!(
                    dom::nombre(&self.handle).as_deref(),
                    Some("button") | Some("input") | Some("select") | Some("textarea") | Some("option") | Some("optgroup") | Some("fieldset")
                ) && self.attr("disabled").is_none()
            }
            PseudoClase::Checked => self.attr("checked").is_some(),
            PseudoClase::Required => self.attr("required").is_some(),
            PseudoClase::Optional => self.attr("required").is_none(),
            PseudoClase::ReadOnly | PseudoClase::ReadWrite => false,
            // Estados de interaccion: una foto estatica no los tiene.
            _ => false,
        }
    }

    fn match_pseudo_element(
        &self,
        _pe: &PseudoElemento,
        _context: &mut MatchingContext<MotorSelectors>,
    ) -> bool {
        false
    }

    fn apply_selector_flags(&self, _flags: ElementSelectorFlags) {}

    fn is_link(&self) -> bool {
        matches!(dom::nombre(&self.handle).as_deref(), Some("a") | Some("area"))
            && self.attr("href").is_some()
    }

    fn is_html_slot_element(&self) -> bool {
        dom::nombre(&self.handle).as_deref() == Some("slot")
    }

    fn has_id(&self, id: &Atom, case_sensitivity: CaseSensitivity) -> bool {
        match self.attr("id") {
            Some(v) => case_sensitivity.eq(v.as_bytes(), id.como_str().as_bytes()),
            None => false,
        }
    }

    fn has_class(&self, name: &Atom, case_sensitivity: CaseSensitivity) -> bool {
        match self.attr("class") {
            Some(v) => v
                .split(|c: char| c.is_ascii_whitespace())
                .any(|tok| case_sensitivity.eq(tok.as_bytes(), name.como_str().as_bytes())),
            None => false,
        }
    }

    fn has_custom_state(&self, _name: &Atom) -> bool {
        false
    }

    fn imported_part(&self, _name: &Atom) -> Option<Atom> {
        None
    }

    fn is_part(&self, _name: &Atom) -> bool {
        false
    }

    fn is_empty(&self) -> bool {
        let hijos = dom::hijos(&self.handle);
        hijos.iter().all(|h| match &h.data {
            NodeData::Text { contents } => contents.borrow().is_empty(),
            NodeData::Comment { .. } | NodeData::ProcessingInstruction { .. } => true,
            _ => false,
        })
    }

    fn is_root(&self) -> bool {
        dom::padre(&self.handle)
            .map(|p| !dom::es_elemento(&p))
            .unwrap_or(true)
    }

    fn ignores_nth_child_selectors(&self) -> bool {
        false
    }

    fn add_element_unique_hashes(&self, _filter: &mut BloomFilter) -> bool {
        false
    }
}

/// True si el elemento casa con la lista de selectores.
pub fn coincide(elem: &Elem, lista: &ListaSelector) -> bool {
    let mut caches = SelectorCaches::default();
    let mut ctx = MatchingContext::<MotorSelectors>::new(
        MatchingMode::Normal,
        None,
        &mut caches,
        QuirksMode::NoQuirks,
        NeedsSelectorFlags::No,
        MatchingForInvalidation::No,
    );
    lista
        .slice()
        .iter()
        .any(|sel| matches_selector(sel, 0, None, elem, &mut ctx))
}

/// Si algun selector de la lista casa con el elemento, devuelve la
/// especificidad mas alta de los que casaron (para la cascada CSS).
pub fn especificidad_coincidente(elem: &Elem, lista: &ListaSelector) -> Option<u32> {
    let mut caches = SelectorCaches::default();
    let mut ctx = MatchingContext::<MotorSelectors>::new(
        MatchingMode::Normal,
        None,
        &mut caches,
        QuirksMode::NoQuirks,
        NeedsSelectorFlags::No,
        MatchingForInvalidation::No,
    );
    let mut mejor: Option<u32> = None;
    for sel in lista.slice() {
        if matches_selector(sel, 0, None, elem, &mut ctx) {
            let esp = sel.specificity();
            mejor = Some(match mejor {
                Some(m) => m.max(esp),
                None => esp,
            });
        }
    }
    mejor
}

/// Devuelve al handle del elemento que casa con un selector suelto (para tests).
pub fn coincide_handle(handle: &Handle, selector: &str) -> bool {
    match parsear_lista(selector) {
        Ok(lista) => coincide(&Elem::nuevo(handle.clone()), &lista),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn primer(html: &str, tag: &str) -> Handle {
        let doc = dom::parsear(html);
        dom::buscar(&doc, tag).expect("elemento")
    }

    #[test]
    fn etiqueta_y_clase() {
        let h = primer("<div class=\"caja roja\" id=\"a\">x</div>", "div");
        assert!(coincide_handle(&h, "div"));
        assert!(coincide_handle(&h, ".caja"));
        assert!(coincide_handle(&h, ".roja"));
        assert!(coincide_handle(&h, "#a"));
        assert!(!coincide_handle(&h, ".azul"));
        assert!(!coincide_handle(&h, "#b"));
    }

    #[test]
    fn descendencia_e_hijo() {
        let doc = dom::parsear("<body><div><p><span>x</span></p></div></body>");
        let span = dom::buscar(&doc, "span").unwrap();
        assert!(coincide_handle(&span, "div span"));
        assert!(coincide_handle(&span, "div > p > span"));
        assert!(!coincide_handle(&span, "body > span"));
        assert!(coincide_handle(&span, "body p span"));
    }

    #[test]
    fn hermanos() {
        let doc = dom::parsear("<div><h1>a</h1><p>b</p><p>c</p></div>");
        let mut lista = Vec::new();
        dom::recorrer_elementos(&doc, &mut |h| {
            if dom::nombre(h).as_deref() == Some("p") {
                lista.push(h.clone());
            }
        });
        assert!(coincide_handle(&lista[0], "h1 + p"));
        assert!(coincide_handle(&lista[1], "h1 ~ p"));
        assert!(!coincide_handle(&lista[1], "h1 + p"));
    }

    #[test]
    fn atributos_y_pseudos() {
        let doc = dom::parsear("<a href=\"https://x\">x</a><input type=text required><p></p>");
        let a = dom::buscar(&doc, "a").unwrap();
        assert!(coincide_handle(&a, "a[href]"));
        assert!(coincide_handle(&a, "[href^='https']"));
        assert!(coincide_handle(&a, ":link"));
        let inp = dom::buscar(&doc, "input").unwrap();
        assert!(coincide_handle(&inp, "input[required]"));
        let p = dom::buscar(&doc, "p").unwrap();
        assert!(coincide_handle(&p, ":empty"));
        assert!(coincide_handle(&doc, ":root"));
    }

    #[test]
    fn selector_invalido() {
        assert!(parsear_lista("div >").is_err());
        assert!(parsear_lista("div..x").is_err());
    }
}
