//! Colores con soporte hex, rgb, rgba, hsl, hsla, nombres CSS e interpolacion intermedia.

use crate::Rango;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32, // 0.0 a 1.0
}

impl Color {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    pub fn con_alpha(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self { r, g, b, a: a.clamp(0.0, 1.0) }
    }

    pub fn desde_hex(hex: &str) -> Result<Self, String> {
        let h = hex.trim().trim_start_matches('#');
        let (r, g, b, a) = match h.len() {
            3 => {
                if !h.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Err("hex invalido".into());
                }
                let r = u8::from_str_radix(&h[0..1].repeat(2), 16).map_err(|_| "hex invalido")?;
                let g = u8::from_str_radix(&h[1..2].repeat(2), 16).map_err(|_| "hex invalido")?;
                let b = u8::from_str_radix(&h[2..3].repeat(2), 16).map_err(|_| "hex invalido")?;
                (r, g, b, 1.0f32)
            }
            6 => {
                let r = u8::from_str_radix(&h[0..2], 16).map_err(|_| "hex invalido")?;
                let g = u8::from_str_radix(&h[2..4], 16).map_err(|_| "hex invalido")?;
                let b = u8::from_str_radix(&h[4..6], 16).map_err(|_| "hex invalido")?;
                (r, g, b, 1.0f32)
            }
            8 => {
                let r = u8::from_str_radix(&h[0..2], 16).map_err(|_| "hex invalido")?;
                let g = u8::from_str_radix(&h[2..4], 16).map_err(|_| "hex invalido")?;
                let b = u8::from_str_radix(&h[4..6], 16).map_err(|_| "hex invalido")?;
                let a = u8::from_str_radix(&h[6..8], 16).map_err(|_| "hex invalido")? as f32 / 255.0;
                (r, g, b, a)
            }
            _ => return Err("hex debe tener 3, 6 u 8 digitos".into()),
        };
        Ok(Self { r, g, b, a })
    }

    /// Parsea "rgb(r,g,b)" o "rgba(r,g,b,a)".
    pub fn desde_rgb_texto(s: &str) -> Result<Self, String> {
        let t = s.trim().to_lowercase();
        let inner = t
            .trim_start_matches("rgba(")
            .trim_start_matches("rgb(")
            .trim_end_matches(')');
        let partes: Vec<&str> = inner.split(',').map(|x| x.trim()).collect();
        if partes.len() < 3 || partes.len() > 4 {
            return Err("rgb/rgba invalido".into());
        }
        let r: u8 = parsear_canal(partes[0])?;
        let g: u8 = parsear_canal(partes[1])?;
        let b: u8 = parsear_canal(partes[2])?;
        let a = if partes.len() == 4 {
            partes[3].parse::<f32>().map_err(|_| "alpha invalido")?.clamp(0.0, 1.0)
        } else {
            1.0
        };
        Ok(Self { r, g, b, a })
    }

    /// Parsea "hsl(h,s%,l%)" o "hsla(...)".
    pub fn desde_hsl_texto(s: &str) -> Result<Self, String> {
        let t = s.trim().to_lowercase();
        let inner = t
            .trim_start_matches("hsla(")
            .trim_start_matches("hsl(")
            .trim_end_matches(')');
        let partes: Vec<&str> = inner.split(',').map(|x| x.trim()).collect();
        if partes.len() < 3 || partes.len() > 4 {
            return Err("hsl/hsla invalido".into());
        }
        let h: f64 = partes[0].trim_end_matches("deg").parse().map_err(|_| "h invalido")?;
        let sat: f64 = (partes[1].trim_end_matches('%').parse::<f64>().map_err(|_| "s invalido")?) / 100.0;
        let lig: f64 = (partes[2].trim_end_matches('%').parse::<f64>().map_err(|_| "l invalido")?) / 100.0;
        let a = if partes.len() == 4 {
            partes[3].parse::<f32>().map_err(|_| "alpha invalido")?.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let (r, g, b) = hsl_a_rgb(h, sat, lig);
        Ok(Self { r, g, b, a })
    }

    /// Parser unificado: hex, rgb, rgba, hsl, hsla, nombres CSS.
    pub fn desde_texto(s: &str) -> Result<Self, String> {
        let t = s.trim();
        let low = t.to_lowercase();
        if low.starts_with('#') {
            return Self::desde_hex(t);
        }
        if low.starts_with("rgb") {
            return Self::desde_rgb_texto(t);
        }
        if low.starts_with("hsl") {
            return Self::desde_hsl_texto(t);
        }
        // Nombres CSS comunes.
        if let Some(c) = nombre_color(&low) {
            return Ok(c);
        }
        Err(format!("color no reconocido: {}", t))
    }

    pub fn a_hex(&self) -> String {
        if (self.a - 1.0).abs() < 0.001 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!(
                "#{:02x}{:02x}{:02x}{:02x}",
                self.r, self.g, self.b, (self.a * 255.0) as u8
            )
        }
    }

    pub fn desde_rgb(r: u8, g: u8, b: u8) -> Self {
        Self::new(r, g, b)
    }

    /// Interpolacion lineal entre dos colores (color intermedio).
    pub fn interpolar(a: Color, b: Color, porcentaje: f64) -> Color {
        let p = porcentaje.clamp(0.0, 1.0);
        Color {
            r: (a.r as f64 + (b.r as f64 - a.r as f64) * p) as u8,
            g: (a.g as f64 + (b.g as f64 - a.g as f64) * p) as u8,
            b: (a.b as f64 + (b.b as f64 - a.b as f64) * p) as u8,
            a: (a.a as f64 + (b.a as f64 - a.a as f64) * p) as f32,
        }
    }

    /// Genera un color intermedio usando un rango de colores (min..max).
    pub fn interpolar_rango(color_min: Color, color_max: Color, rango: &Rango, valor: f64) -> Color {
        let p = rango.porcentaje(valor);
        Self::interpolar(color_min, color_max, p)
    }
}

fn parsear_canal(s: &str) -> Result<u8, String> {
    let v = s.trim();
    if v.ends_with('%') {
        let n: f64 = v.trim_end_matches('%').parse().map_err(|_| "canal invalido")?;
        Ok((n.clamp(0.0, 100.0) * 2.55).round() as u8)
    } else {
        let n: i32 = v.parse().map_err(|_| "canal invalido")?;
        Ok(n.clamp(0, 255) as u8)
    }
}

fn hsl_a_rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r1, g1, b1) = match h as u8 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r1 + m) * 255.0).round() as u8,
        ((g1 + m) * 255.0).round() as u8,
        ((b1 + m) * 255.0).round() as u8,
    )
}

fn nombre_color(s: &str) -> Option<Color> {
    // Paleta CSS basica (nombres comunes).
    let (r, g, b) = match s {
        "black" => (0, 0, 0),
        "white" => (255, 255, 255),
        "red" => (255, 0, 0),
        "green" => (0, 128, 0),
        "blue" => (0, 0, 255),
        "yellow" => (255, 255, 0),
        "cyan" | "aqua" => (0, 255, 255),
        "magenta" | "fuchsia" => (255, 0, 255),
        "gray" | "grey" => (128, 128, 128),
        "silver" => (192, 192, 192),
        "maroon" => (128, 0, 0),
        "olive" => (128, 128, 0),
        "lime" => (0, 255, 0),
        "teal" => (0, 128, 128),
        "navy" => (0, 0, 128),
        "purple" => (128, 0, 128),
        "orange" => (255, 165, 0),
        "pink" => (255, 192, 203),
        "brown" => (165, 42, 42),
        "transparent" => (0, 0, 0),
        _ => return None,
    };
    let a = if s == "transparent" { 0.0 } else { 1.0 };
    Some(Color { r, g, b, a })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_y_roundtrip() {
        let c = Color::desde_hex("#ff0000").unwrap();
        assert_eq!(c.a_hex(), "#ff0000");
    }

    #[test]
    fn interpolar_medio() {
        let a = Color::desde_hex("#ff0000").unwrap();
        let b = Color::desde_hex("#0000ff").unwrap();
        let m = Color::interpolar(a, b, 0.5);
        assert_eq!(m.r, 127);
        assert_eq!(m.g, 0);
        assert_eq!(m.b, 127);
    }

    #[test]
    fn rgb_texto() {
        let c = Color::desde_texto("rgb(255, 0, 0)").unwrap();
        assert_eq!(c, Color::new(255, 0, 0));
    }

    #[test]
    fn rgba_texto() {
        let c = Color::desde_texto("rgba(0, 0, 255, 0.5)").unwrap();
        assert_eq!(c.r, 0);
        assert_eq!(c.b, 255);
        assert!((c.a - 0.5).abs() < 0.01);
    }

    #[test]
    fn hsl_texto() {
        let c = Color::desde_texto("hsl(0, 100%, 50%)").unwrap();
        assert_eq!(c, Color::new(255, 0, 0));
    }

    #[test]
    fn nombre_color() {
        let c = Color::desde_texto("orange").unwrap();
        assert_eq!(c.r, 255);
        assert_eq!(c.g, 165);
        assert_eq!(c.b, 0);
    }

    #[test]
    fn hex_corto_y_largo() {
        assert_eq!(Color::desde_texto("#f0a").unwrap(), Color::new(255, 0, 170));
        let c = Color::desde_hex("#11223380").unwrap();
        assert_eq!((c.r, c.g, c.b), (17, 34, 51));
        assert!((c.a - 128.0 / 255.0).abs() < 0.01);
        assert_eq!(c.a_hex(), "#11223380");
    }

    #[test]
    fn hex_invalido_falla() {
        assert!(Color::desde_hex("#zzz").is_err());
        assert!(Color::desde_hex("#12345").is_err());
        assert!(Color::desde_hex("#1234567g").is_err());
    }

    #[test]
    fn hsl_varios_y_wrap() {
        assert_eq!(Color::desde_texto("hsl(120, 100%, 50%)").unwrap(), Color::new(0, 255, 0));
        assert_eq!(Color::desde_texto("hsl(240, 100%, 50%)").unwrap(), Color::new(0, 0, 255));
        assert_eq!(Color::desde_texto("hsl(360, 100%, 50%)").unwrap(), Color::new(255, 0, 0));
    }

    #[test]
    fn interpolar_clamp_y_alpha() {
        let a = Color::con_alpha(0, 0, 0, 0.0);
        let b = Color::con_alpha(200, 100, 50, 1.0);
        assert_eq!(Color::interpolar(a, b, -1.0), a);
        assert_eq!(Color::interpolar(a, b, 5.0), b);
        let m = Color::interpolar(a, b, 0.5);
        assert_eq!((m.r, m.g, m.b), (100, 50, 25));
        assert!((m.a - 0.5).abs() < 0.01);
    }

    #[test]
    fn color_transparente_y_desconocido() {
        let t = Color::desde_texto("transparent").unwrap();
        assert_eq!(t.a, 0.0);
        assert_eq!(t.a_hex(), "#00000000");
        assert!(Color::desde_texto("chartreuse").is_err());
        assert!(Color::desde_rgb_texto("rgb(300, -5, 10)").is_ok());
    }
}
