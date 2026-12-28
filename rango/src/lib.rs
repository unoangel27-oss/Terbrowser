//! Rango: motor de calculo por rangos de Terbrowser.
//!
//! Estandar: toda propiedad tiene un minimo y un maximo.
//! Sintaxis: `[min: VALOR | max: VALOR]`
//!
//! Rango es solo calculo: no dibuja, no navega, no guarda estado.
//! El motor web (Terbrowser) lo usa para calcular valores intermedios de
//! color, tamano, posicion, velocidad, opacidad, blur, rotacion, etc.

pub mod catalogo;
pub mod color;
pub mod propiedad;

pub use catalogo::{Catalogo, PropiedadCalculada};
pub use color::Color;
pub use propiedad::{Propiedad, Unidad, Valor};

/// Rango numerico. Base del motor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rango {
    pub min: f64,
    pub max: f64,
}

impl Rango {
    pub fn new(min: f64, max: f64) -> Self {
        Self { min, max }
    }

    /// Calcula un valor a partir de un porcentaje (0.0 a 1.0).
    pub fn valor(&self, porcentaje: f64) -> f64 {
        let p = porcentaje.clamp(0.0, 1.0);
        self.min + (self.max - self.min) * p
    }

    /// Calcula el porcentaje que representa un valor dentro del rango.
    pub fn porcentaje(&self, valor: f64) -> f64 {
        if (self.max - self.min).abs() < f64::EPSILON {
            return 0.0;
        }
        ((valor - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }

    /// Ajusta un valor al rango (lo limita entre min y max).
    /// Si el rango esta invertido, usa los extremos ordenados para no paniquear.
    pub fn limitar(&self, valor: f64) -> f64 {
        let (lo, hi) = if self.min <= self.max {
            (self.min, self.max)
        } else {
            (self.max, self.min)
        };
        valor.clamp(lo, hi)
    }

    /// Interpola entre dos valores absolutos usando el rango como referencia.
    /// Un valor `v` dentro del rango se mapea a `a..b`.
    pub fn interpolar(&self, v: f64, a: f64, b: f64) -> f64 {
        a + (b - a) * self.porcentaje(v)
    }
}

/// Parsea la sintaxis `[min: X | max: Y]`.
/// Devuelve `(min_texto, max_texto)`.
pub fn parsear_rango(texto: &str) -> Result<(String, String), String> {
    let t = texto.trim();
    if !t.starts_with('[') || !t.ends_with(']') {
        return Err("el rango debe empezar con '[' y terminar con ']'".into());
    }
    let inner = &t[1..t.len() - 1];
    let partes: Vec<&str> = inner.split('|').collect();
    if partes.len() != 2 {
        return Err("el rango debe tener min y max separados por '|'".into());
    }
    let mut min_val: Option<String> = None;
    let mut max_val: Option<String> = None;
    for parte in partes {
        let kv: Vec<&str> = parte.splitn(2, ':').collect();
        if kv.len() != 2 {
            return Err("cada parte debe ser 'min: valor' o 'max: valor'".into());
        }
        let clave = kv[0].trim().to_lowercase();
        let valor = kv[1].trim().to_string();
        match clave.as_str() {
            "min" => {
                if min_val.is_some() {
                    return Err("clave 'min' repetida".into());
                }
                min_val = Some(valor);
            }
            "max" => {
                if max_val.is_some() {
                    return Err("clave 'max' repetida".into());
                }
                max_val = Some(valor);
            }
            _ => return Err(format!("clave desconocida: {}", clave)),
        }
    }
    match (min_val, max_val) {
        (Some(min), Some(max)) => Ok((min, max)),
        _ => Err("faltan min o max".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rango_valor() {
        let r = Rango::new(1.0, 300.0);
        let v = r.valor(0.8);
        assert!((v - 240.2).abs() < 0.01);
    }

    #[test]
    fn rango_porcentaje() {
        let r = Rango::new(0.0, 500.0);
        assert!((r.porcentaje(250.0) - 0.5).abs() < 0.001);
    }

    #[test]
    fn rango_interpolar() {
        let r = Rango::new(0.0, 100.0);
        assert!((r.interpolar(25.0, 10.0, 50.0) - 20.0).abs() < 0.001);
    }

    #[test]
    fn parsea_rango() {
        let (min, max) = parsear_rango("[min: 1px | max: 300px]").unwrap();
        assert_eq!(min, "1px");
        assert_eq!(max, "300px");
    }

    #[test]
    fn rango_limitar_y_extremos() {
        let r = Rango::new(10.0, 20.0);
        assert_eq!(r.limitar(5.0), 10.0);
        assert_eq!(r.limitar(15.0), 15.0);
        assert_eq!(r.limitar(99.0), 20.0);
        assert_eq!(r.valor(-0.5), 10.0);
        assert_eq!(r.valor(2.0), 20.0);
        assert_eq!(r.porcentaje(5.0), 0.0);
        assert_eq!(r.porcentaje(99.0), 1.0);
    }

    #[test]
    fn rango_invertido_no_paniquea() {
        let r = Rango::new(20.0, 10.0);
        assert_eq!(r.limitar(5.0), 10.0);
        assert_eq!(r.limitar(15.0), 15.0);
        assert_eq!(r.limitar(99.0), 20.0);
    }

    #[test]
    fn rango_degenerado() {
        let r = Rango::new(7.0, 7.0);
        assert_eq!(r.porcentaje(7.0), 0.0);
        assert_eq!(r.valor(0.9), 7.0);
        assert_eq!(r.interpolar(7.0, 10.0, 50.0), 10.0);
    }

    #[test]
    fn parsear_rango_acepta_orden_y_mayusculas() {
        let (min, max) = parsear_rango("[ MAX: 300px | MIN: 1px ]").unwrap();
        assert_eq!(min, "1px");
        assert_eq!(max, "300px");
    }

    #[test]
    fn parsear_rango_rechaza_errores() {
        assert!(parsear_rango("min: 1px | max: 300px").is_err());
        assert!(parsear_rango("[min: 1px | max: 300px | extra: 2px]").is_err());
        assert!(parsear_rango("[min: 1px | min: 2px]").is_err());
        assert!(parsear_rango("[foo: 1px | max: 2px]").is_err());
        assert!(parsear_rango("[1px | 2px]").is_err());
    }
}
