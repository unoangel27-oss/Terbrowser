//! Catalogo de propiedades que Rango sabe calcular.
//!
//! Cada propiedad tiene un rango por defecto `[min | max]` y una unidad.
//! El motor web puede pedir un valor intermedio con un porcentaje (0.0 a 1.0)
//! o con un valor absoluto dentro del rango.

use crate::color::Color;
use crate::propiedad::{Propiedad, Unidad, Valor};
use crate::Rango;

/// Propiedades que el motor web puede calcular por rangos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PropiedadCalculada {
    // Color
    ColorFondo,
    ColorTexto,
    // Tamano
    Ancho,
    Alto,
    TamanoFuente,
    // Posicion
    PosX,
    PosY,
    // Velocidad
    Velocidad,
    // Efectos
    Opacidad,
    Blur,
    Rotacion,
}

impl PropiedadCalculada {
    pub fn nombre(&self) -> &'static str {
        match self {
            PropiedadCalculada::ColorFondo => "background-color",
            PropiedadCalculada::ColorTexto => "color",
            PropiedadCalculada::Ancho => "width",
            PropiedadCalculada::Alto => "height",
            PropiedadCalculada::TamanoFuente => "font-size",
            PropiedadCalculada::PosX => "pos-x",
            PropiedadCalculada::PosY => "pos-y",
            PropiedadCalculada::Velocidad => "velocidad",
            PropiedadCalculada::Opacidad => "opacity",
            PropiedadCalculada::Blur => "blur",
            PropiedadCalculada::Rotacion => "rotate",
        }
    }

    /// Rango por defecto de la propiedad (min, max, unidad).
    pub fn rango_por_defecto(&self) -> (f64, f64, Unidad) {
        match self {
            PropiedadCalculada::ColorFondo | PropiedadCalculada::ColorTexto => (0.0, 255.0, Unidad::Ninguna),
            PropiedadCalculada::Ancho => (0.0, 1920.0, Unidad::Px),
            PropiedadCalculada::Alto => (0.0, 1080.0, Unidad::Px),
            PropiedadCalculada::TamanoFuente => (1.0, 300.0, Unidad::Px),
            PropiedadCalculada::PosX => (0.0, 1920.0, Unidad::Px),
            PropiedadCalculada::PosY => (0.0, 1080.0, Unidad::Px),
            PropiedadCalculada::Velocidad => (0.0, 1000.0, Unidad::Px),
            PropiedadCalculada::Opacidad => (0.0, 1.0, Unidad::Ninguna),
            PropiedadCalculada::Blur => (0.0, 50.0, Unidad::Px),
            PropiedadCalculada::Rotacion => (0.0, 360.0, Unidad::Deg),
        }
    }
}

/// Catalogo de propiedades con sus rangos. Es el punto de entrada del motor web.
#[derive(Debug, Clone)]
pub struct Catalogo {
    propiedades: Vec<(PropiedadCalculada, Propiedad)>,
}

impl Default for Catalogo {
    fn default() -> Self {
        Self::nuevo()
    }
}

impl Catalogo {
    /// Crea el catalogo con los rangos por defecto.
    pub fn nuevo() -> Self {
        let mut c = Self { propiedades: Vec::new() };
        for p in [
            PropiedadCalculada::ColorFondo,
            PropiedadCalculada::ColorTexto,
            PropiedadCalculada::Ancho,
            PropiedadCalculada::Alto,
            PropiedadCalculada::TamanoFuente,
            PropiedadCalculada::PosX,
            PropiedadCalculada::PosY,
            PropiedadCalculada::Velocidad,
            PropiedadCalculada::Opacidad,
            PropiedadCalculada::Blur,
            PropiedadCalculada::Rotacion,
        ] {
            let (min, max, unidad) = p.rango_por_defecto();
            let prop = Propiedad::new(p.nombre(), min, max, unidad).expect("nombre valido");
            c.propiedades.push((p, prop));
        }
        c
    }

    /// Cambia el rango de una propiedad. Devuelve error si min > max.
    pub fn definir_rango(&mut self, p: PropiedadCalculada, min: f64, max: f64) -> Result<(), String> {
        if min > max {
            return Err(format!("rango invalido para {}: min {} > max {}", p.nombre(), min, max));
        }
        for (k, prop) in self.propiedades.iter_mut() {
            if *k == p {
                prop.rango = Rango::new(min, max);
                return Ok(());
            }
        }
        Err(format!("propiedad desconocida: {}", p.nombre()))
    }

    /// Calcula el valor de una propiedad a partir de un porcentaje (0.0 a 1.0).
    pub fn calcular(&self, p: PropiedadCalculada, porcentaje: f64) -> Option<Valor> {
        self.propiedades
            .iter()
            .find(|(k, _)| *k == p)
            .map(|(_, prop)| prop.calcular(porcentaje))
    }

    /// Calcula el valor de una propiedad a partir de un valor absoluto dentro de su rango.
    pub fn calcular_desde(&self, p: PropiedadCalculada, valor: f64) -> Option<Valor> {
        self.propiedades
            .iter()
            .find(|(k, _)| *k == p)
            .map(|(_, prop)| {
                let porcentaje = prop.porcentaje(valor);
                prop.calcular(porcentaje)
            })
    }

    /// Interpola un color entre `min` y `max` segun el porcentaje (0.0 a 1.0).
    pub fn interpolar_color(&self, min: Color, max: Color, porcentaje: f64) -> Color {
        Color::interpolar(min, max, porcentaje)
    }

    /// Interpola un color entre `min` y `max` segun un valor dentro del rango de color.
    pub fn interpolar_color_en_rango(&self, min: Color, max: Color, valor: f64) -> Color {
        let (lo, hi, _) = PropiedadCalculada::ColorTexto.rango_por_defecto();
        let r = Rango::new(lo, hi);
        Color::interpolar_rango(min, max, &r, valor)
    }

    /// Lista de propiedades con su rango actual.
    pub fn listar(&self) -> Vec<(&'static str, f64, f64, &'static str)> {
        self.propiedades
            .iter()
            .map(|(k, prop)| (k.nombre(), prop.rango.min, prop.rango.max, prop.unidad.como_texto()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tamano_fuente_al_80() {
        let c = Catalogo::nuevo();
        let v = c.calcular(PropiedadCalculada::TamanoFuente, 0.8).unwrap();
        assert!((v.numero - 240.2).abs() < 0.1);
        assert_eq!(v.unidad, Unidad::Px);
    }

    #[test]
    fn color_intermedio() {
        let c = Catalogo::nuevo();
        let rojo = Color::desde_hex("#ff0000").unwrap();
        let azul = Color::desde_hex("#0000ff").unwrap();
        let medio = c.interpolar_color(rojo, azul, 0.5);
        assert_eq!(medio.a_hex(), "#7f007f");
    }

    #[test]
    fn rango_invalido() {
        let mut c = Catalogo::nuevo();
        assert!(c.definir_rango(PropiedadCalculada::Opacidad, 2.0, 1.0).is_err());
    }

    #[test]
    fn desde_valor_absoluto() {
        let c = Catalogo::nuevo();
        let v = c.calcular_desde(PropiedadCalculada::TamanoFuente, 150.0).unwrap();
        assert!((v.numero - 150.0).abs() < 0.2);
    }

    #[test]
    fn todos_los_rangos_por_defecto_son_validos() {
        let c = Catalogo::nuevo();
        let lista = c.listar();
        assert_eq!(lista.len(), 11);
        for (_, min, max, _) in lista {
            assert!(min <= max);
        }
        for p in [
            PropiedadCalculada::ColorFondo,
            PropiedadCalculada::ColorTexto,
            PropiedadCalculada::Ancho,
            PropiedadCalculada::Alto,
            PropiedadCalculada::TamanoFuente,
            PropiedadCalculada::PosX,
            PropiedadCalculada::PosY,
            PropiedadCalculada::Velocidad,
            PropiedadCalculada::Opacidad,
            PropiedadCalculada::Blur,
            PropiedadCalculada::Rotacion,
        ] {
            assert!(c.calcular(p, 0.0).is_some());
            assert!(c.calcular(p, 1.0).is_some());
        }
    }

    #[test]
    fn extremos_y_rango_redefinido() {
        let mut c = Catalogo::nuevo();
        assert_eq!(c.calcular(PropiedadCalculada::Opacidad, 0.0).unwrap().numero, 0.0);
        assert_eq!(c.calcular(PropiedadCalculada::Opacidad, 1.0).unwrap().numero, 1.0);
        c.definir_rango(PropiedadCalculada::Ancho, 100.0, 500.0).unwrap();
        let v = c.calcular(PropiedadCalculada::Ancho, 0.5).unwrap();
        assert!((v.numero - 300.0).abs() < 0.001);
        assert_eq!(c.calcular_desde(PropiedadCalculada::Ancho, 100.0).unwrap().numero, 100.0);
    }

    #[test]
    fn interpolar_color_en_rango_respeta_extremos() {
        let c = Catalogo::nuevo();
        let rojo = Color::desde_hex("#ff0000").unwrap();
        let azul = Color::desde_hex("#0000ff").unwrap();
        assert_eq!(c.interpolar_color_en_rango(rojo, azul, 0.0), rojo);
        assert_eq!(c.interpolar_color_en_rango(rojo, azul, 255.0), azul);
        assert_eq!(c.interpolar_color_en_rango(rojo, azul, 127.5).a_hex(), "#7f007f");
    }
}
