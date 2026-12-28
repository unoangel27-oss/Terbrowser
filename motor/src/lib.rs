//! Terbrowser: motor web que convierte HTML y CSS en pixeles RGBA nitidos.
//!
//! Flujo: HTML (html5ever) -> CSS + selectores (cssparser + selectors) ->
//! estilos calculados con Rango -> layout de cajas -> pixeles con tiny-skia y
//! ab_glyph -> PNG.
//!
//! API principal:
//! ```no_run
//! let pixmap = motor::render("<h1>Hola mundo</h1>", 800, 600).unwrap();
//! pixmap.save_png("/tmp/hola.png").unwrap();
//! ```

pub mod css;
pub mod dom;
pub mod layout;
pub mod paint;
pub mod selector;
pub mod style;

pub use tiny_skia::Pixmap;

use rango::Color;

/// Fondo blanco opaco por defecto.
fn blanco() -> Color {
    Color::new(255, 255, 255)
}

/// Renderiza un documento HTML completo a un `Pixmap` RGBA de `ancho` x `alto`.
///
/// El lienzo se pinta de blanco y encima se aplica el fondo de `html` (o el de
/// `body` si `html` no tiene), como hace un navegador con el fondo del lienzo.
pub fn render(html: &str, ancho: u32, alto: u32) -> Result<Pixmap, String> {
    if ancho == 0 || alto == 0 {
        return Err(format!("dimensiones invalidas: {}x{}", ancho, alto));
    }
    let doc = dom::parsear(html);
    let estilos = style::estilos_documento(&doc, ancho as f32, alto as f32);
    let pagina = layout::construir(&doc, &estilos, ancho as f32, alto as f32);

    let fondo_canvas = dom::buscar(&doc, "html")
        .and_then(|h| style::estilo_de(&estilos, &h).cloned())
        .and_then(|e| e.fondo)
        .or_else(|| {
            dom::buscar(&doc, "body")
                .and_then(|h| style::estilo_de(&estilos, &h).cloned())
                .and_then(|e| e.fondo)
        })
        .unwrap_or_else(blanco);

    match pagina {
        Some(caja) => paint::pintar(&caja, ancho, alto, fondo_canvas),
        None => {
            let mut pixmap = Pixmap::new(ancho, alto)
                .ok_or_else(|| format!("dimensiones invalidas: {}x{}", ancho, alto))?;
            let f = fondo_canvas;
            let mut paint = tiny_skia::Paint::default();
            paint.set_color(tiny_skia::Color::from_rgba8(
                f.r,
                f.g,
                f.b,
                (f.a * 255.0).round().clamp(0.0, 255.0) as u8,
            ));
            if let Some(rect) = tiny_skia::Rect::from_xywh(0.0, 0.0, ancho as f32, alto as f32) {
                pixmap.fill_rect(rect, &paint, tiny_skia::Transform::identity(), None);
            }
            Ok(pixmap)
        }
    }
}

/// Renderiza un documento HTML y devuelve los bytes de un PNG RGBA.
pub fn render_png(html: &str, ancho: u32, alto: u32) -> Result<Vec<u8>, String> {
    let pixmap = render(html, ancho, alto)?;
    pixmap
        .encode_png()
        .map_err(|e| format!("no se pudo codificar el PNG: {}", e))
}

/// Renderiza un archivo HTML y escribe el PNG en `salida`.
pub fn render_archivo<P: AsRef<std::path::Path>, Q: AsRef<std::path::Path>>(
    entrada: P,
    salida: Q,
    ancho: u32,
    alto: u32,
) -> Result<(), String> {
    let ruta = entrada.as_ref();
    let html = std::fs::read_to_string(ruta)
        .map_err(|e| format!("no se pudo leer {}: {}", ruta.display(), e))?;
    let pixmap = render(&html, ancho, alto)?;
    let destino = salida.as_ref();
    pixmap
        .save_png(destino)
        .map_err(|e| format!("no se pudo escribir {}: {}", destino.display(), e))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOLA: &str = r#"<!doctype html>
<html lang="es"><head><meta charset="utf-8"><title>Hola mundo</title>
<style>
  body { margin: 0; padding: 48px; background-color: #ffffff; color: #111111; font-family: sans-serif; font-size: 36px; }
  h1 { margin: 0; color: #111111; font-size: 48px; }
</style></head><body><h1>Hola mundo</h1></body></html>"#;

    #[test]
    fn render_hola_mundo_tiene_texto_oscuro_sobre_blanco() {
        let pixmap = render(HOLA, 800, 600).unwrap();
        assert_eq!(pixmap.width(), 800);
        assert_eq!(pixmap.height(), 600);
        let data = pixmap.data();
        // esquina blanca
        assert_eq!(&data[0..4], &[255, 255, 255, 255]);
        // contar pixeles oscuros en la zona del h1 (x 48..600, y 48..120)
        let mut oscuros = 0usize;
        for y in 48..130u32 {
            for x in 48..650u32 {
                let i = ((y * 800 + x) * 4) as usize;
                if data[i] < 100 && data[i + 1] < 100 && data[i + 2] < 100 {
                    oscuros += 1;
                }
            }
        }
        assert!(oscuros > 1000, "pocos pixeles de texto: {}", oscuros);
        // zona inferior debe seguir blanca
        let i = ((590 * 800 + 400) * 4) as usize;
        assert_eq!(&data[i..i + 4], &[255, 255, 255, 255]);
    }

    #[test]
    fn render_estilos_pinta_cajas_de_colores() {
        let html = r#"<html><head><style>
            body { margin: 0; padding: 32px; background-color: #f4f4f0; font-size: 20px; }
            .caja-roja { width: 240px; height: 80px; margin: 0 0 16px 0; padding: 12px; background-color: #d64545; color: #ffffff; font-size: 18px; }
            .caja-azul { width: 360px; height: 100px; margin: 0 0 16px 0; padding: 12px; background-color: #2d6cb5; color: #ffffff; font-size: 18px; }
        </style></head><body><div class="caja-roja">Caja roja</div><div class="caja-azul">Caja azul</div></body></html>"#;
        let pixmap = render(html, 800, 400).unwrap();
        let px = |x: u32, y: u32| -> [u8; 4] {
            let i = ((y * 800 + x) * 4) as usize;
            [pixmap.data()[i], pixmap.data()[i + 1], pixmap.data()[i + 2], pixmap.data()[i + 3]]
        };
        assert_eq!(px(0, 0), [0xf4, 0xf4, 0xf0, 255]);
        // centro del fondo de la caja roja (borde izquierdo x=32, borde superior y=32)
        assert_eq!(px(40, 40), [0xd6, 0x45, 0x45, 255]);
        // caja azul: empieza en y = 32 + 104 + 16 = 152
        assert_eq!(px(40, 160), [0x2d, 0x6c, 0xb5, 255]);
    }

    #[test]
    fn render_png_valido() {
        let bytes = render_png("<p style=\"color:red\">Hola</p>", 320, 200).unwrap();
        assert_eq!(&bytes[0..8], &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
    }

    #[test]
    fn render_cero_es_error() {
        assert!(render("<p>x</p>", 0, 100).is_err());
    }
}
