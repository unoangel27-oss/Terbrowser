//! Rasterizado: fondos, bordes y texto nítido sobre un `Pixmap` RGBA.
//!
//! Usa `ab_glyph` para medir y dibujar glifos con cobertura analítica y
//! `tiny-skia` para los rectángulos y bordes. Los tamaños de fuente en CSS
//! (`em`) se convierten a la escala de la fuente con `units_per_em`.

use std::sync::OnceLock;

use ab_glyph::{point, Font, FontArc, GlyphId, PxScale, ScaleFont};
use rango::Color;
use tiny_skia::{Paint as SkPaint, PathBuilder, Pixmap, Rect as SkRect, Transform};

use crate::layout::{BordeLado, Caja, Contenido, TextoPintado};
use crate::style::{Estilo, EstiloBorde, FamiliaFuente};

struct Fuentes {
    sans: [FontArc; 4],
    serif: [FontArc; 4],
    mono: [FontArc; 4],
}

static FUENTES: OnceLock<Fuentes> = OnceLock::new();

const RESPALDO: &[&str] = &[
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
];

fn cargar(preferidas: &[&str]) -> FontArc {
    for ruta in preferidas.iter().chain(RESPALDO.iter()) {
        if let Ok(bytes) = std::fs::read(ruta) {
            if let Ok(fuente) = FontArc::try_from_vec(bytes) {
                return fuente;
            }
        }
    }
    panic!("Terbrowser: no se encontro ninguna fuente TrueType para dibujar texto");
}

fn fuentes() -> &'static Fuentes {
    FUENTES.get_or_init(|| {
        let d = "/usr/share/fonts/truetype/dejavu";
        let l = "/usr/share/fonts/truetype/liberation";
        Fuentes {
            sans: [
                cargar(&[
                    &format!("{d}/DejaVuSans.ttf"),
                    &format!("{l}/LiberationSans-Regular.ttf"),
                ]),
                cargar(&[
                    &format!("{d}/DejaVuSans-Bold.ttf"),
                    &format!("{l}/LiberationSans-Bold.ttf"),
                ]),
                cargar(&[
                    &format!("{l}/LiberationSans-Italic.ttf"),
                    &format!("{d}/DejaVuSans.ttf"),
                ]),
                cargar(&[
                    &format!("{l}/LiberationSans-BoldItalic.ttf"),
                    &format!("{d}/DejaVuSans-Bold.ttf"),
                ]),
            ],
            serif: [
                cargar(&[
                    &format!("{d}/DejaVuSerif.ttf"),
                    &format!("{l}/LiberationSerif-Regular.ttf"),
                ]),
                cargar(&[
                    &format!("{d}/DejaVuSerif-Bold.ttf"),
                    &format!("{l}/LiberationSerif-Bold.ttf"),
                ]),
                cargar(&[
                    &format!("{l}/LiberationSerif-Italic.ttf"),
                    &format!("{d}/DejaVuSerif.ttf"),
                ]),
                cargar(&[
                    &format!("{l}/LiberationSerif-BoldItalic.ttf"),
                    &format!("{d}/DejaVuSerif-Bold.ttf"),
                ]),
            ],
            mono: [
                cargar(&[
                    &format!("{d}/DejaVuSansMono.ttf"),
                    &format!("{l}/LiberationMono-Regular.ttf"),
                ]),
                cargar(&[
                    &format!("{d}/DejaVuSansMono-Bold.ttf"),
                    &format!("{l}/LiberationMono-Bold.ttf"),
                ]),
                cargar(&[
                    &format!("{d}/DejaVuSansMono-Oblique.ttf"),
                    &format!("{l}/LiberationMono-Italic.ttf"),
                ]),
                cargar(&[
                    &format!("{d}/DejaVuSansMono-BoldOblique.ttf"),
                    &format!("{l}/LiberationMono-BoldItalic.ttf"),
                ]),
            ],
        }
    })
}

fn indice(weight: u16, italic: bool) -> usize {
    let mut i = if weight >= 600 { 1 } else { 0 };
    if italic {
        i += 2;
    }
    i
}

/// Fuente concreta para una familia/peso/estilo del CSS.
pub fn fuente_para(familia: &FamiliaFuente, weight: u16, italic: bool) -> &'static FontArc {
    let f = fuentes();
    let arr = match familia {
        FamiliaFuente::Serif => &f.serif,
        FamiliaFuente::Mono => &f.mono,
        FamiliaFuente::Sans | FamiliaFuente::Nombre(_) => &f.sans,
    };
    &arr[indice(weight, italic)]
}

/// Escala de ab_glyph equivalente a un `font-size` CSS en pixeles.
pub fn escala_px(fuente: &FontArc, font_size: f32) -> PxScale {
    let em = fuente.units_per_em().unwrap_or(2048.0);
    let alto = fuente.height_unscaled();
    PxScale::from(font_size.max(0.0) * alto / em)
}

/// Ascent y descent (ambos positivos) en pixeles para un estilo.
pub fn metricas_texto(estilo: &Estilo) -> (f32, f32) {
    let fuente = fuente_para(&estilo.font_family, estilo.font_weight, estilo.font_italic);
    let scale = escala_px(fuente, estilo.font_size);
    let scaled = fuente.as_scaled(scale);
    (scaled.ascent(), -scaled.descent())
}

fn medida_con(fuente: &FontArc, scale: PxScale, texto: &str) -> f32 {
    let scaled = fuente.as_scaled(scale);
    let mut x = 0.0f32;
    let mut previa: Option<GlyphId> = None;
    for c in texto.chars() {
        let id = fuente.glyph_id(c);
        if let Some(p) = previa {
            x += scaled.kern(p, id);
        }
        x += scaled.h_advance(id);
        previa = Some(id);
    }
    x
}

/// Ancho en pixeles de un texto con el estilo dado (sin saltos de linea).
pub fn ancho_texto(texto: &str, estilo: &Estilo) -> f32 {
    let fuente = fuente_para(&estilo.font_family, estilo.font_weight, estilo.font_italic);
    let scale = escala_px(fuente, estilo.font_size);
    medida_con(fuente, scale, texto)
}

fn paint_de(color: Color, opacidad: f32, antialias: bool) -> Option<SkPaint<'static>> {
    let a = (color.a * opacidad).clamp(0.0, 1.0);
    if a <= 0.0 {
        return None;
    }
    let mut paint = SkPaint::default();
    paint.anti_alias = antialias;
    paint.set_color(tiny_skia::Color::from_rgba8(
        color.r,
        color.g,
        color.b,
        (a * 255.0).round().clamp(0.0, 255.0) as u8,
    ));
    Some(paint)
}

fn rect_redondeado(x: f32, y: f32, w: f32, h: f32, radio: f32) -> Option<tiny_skia::Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let rect = SkRect::from_xywh(x, y, w, h)?;
    let r = radio.min(w / 2.0).min(h / 2.0);
    if r <= 0.25 {
        return Some(PathBuilder::from_rect(rect));
    }
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

/// Rectangulo alineado a pixeles enteros (bordes nitidos).
fn rect_entero(x: f32, y: f32, w: f32, h: f32) -> Option<(f32, f32, f32, f32)> {
    let x0 = x.round();
    let y0 = y.round();
    let x1 = (x + w).round();
    let y1 = (y + h).round();
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    Some((x0, y0, x1 - x0, y1 - y0))
}

fn rellenar_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, color: Color, opacidad: f32) {
    let Some((x0, y0, w0, h0)) = rect_entero(x, y, w, h) else {
        return;
    };
    let Some(paint) = paint_de(color, opacidad, false) else {
        return;
    };
    if let Some(rect) = SkRect::from_xywh(x0, y0, w0, h0) {
        pixmap.fill_rect(rect, &paint, Transform::identity(), None);
    }
}

fn rellenar_redondeado(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radio: f32,
    color: Color,
    opacidad: f32,
) {
    let Some(path) = rect_redondeado(x, y, w, h, radio) else {
        return;
    };
    let Some(paint) = paint_de(color, opacidad, true) else {
        return;
    };
    pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, Transform::identity(), None);
}

/// Rectangulo decorativo con opacidad ya incorporada en el color de borde.
fn pintar_bordes(pixmap: &mut Pixmap, caja: &Caja) {
    let x = caja.x;
    let y = caja.y;
    let w = caja.ancho;
    let h = caja.alto;
    let [bt, br, bb, bl] = [
        caja.bordes[0].ancho,
        caja.bordes[1].ancho,
        caja.bordes[2].ancho,
        caja.bordes[3].ancho,
    ];
    if bt <= 0.0 && br <= 0.0 && bb <= 0.0 && bl <= 0.0 {
        return;
    }
    for (i, borde) in caja.bordes.iter().enumerate() {
        if borde.ancho <= 0.0 || borde.estilo == EstiloBorde::None || borde.color.a <= 0.0 {
            continue;
        }
        if borde.estilo == EstiloBorde::Solid || borde.estilo == EstiloBorde::Double {
            match i {
                0 => rellenar_rect(pixmap, x, y, w, bt, borde.color, caja.opacidad),
                1 => rellenar_rect(pixmap, x + w - br, y, br, h, borde.color, caja.opacidad),
                2 => rellenar_rect(pixmap, x, y + h - bb, w, bb, borde.color, caja.opacidad),
                _ => rellenar_rect(pixmap, x, y, bl, h, borde.color, caja.opacidad),
            }
            continue;
        }
        // dashed / dotted: segmentos a lo largo del lado.
        let (largo, grosor, horizontal) = match i {
            0 => (w, bt, true),
            1 => (h, br, false),
            2 => (w, bb, true),
            _ => (h, bl, false),
        };
        let trazo = match borde.estilo {
            EstiloBorde::Dotted => grosor.max(1.0),
            _ => (borde.ancho * 3.0).max(2.0),
        };
        let hueco = match borde.estilo {
            EstiloBorde::Dotted => grosor.max(1.0),
            _ => borde.ancho.max(1.0),
        };
        let paso = trazo + hueco;
        let mut pos = 0.0f32;
        while pos < largo {
            let seg = trazo.min(largo - pos);
            match (i, horizontal) {
                (0, true) => rellenar_rect(pixmap, x + pos, y, seg, bt, borde.color, caja.opacidad),
                (2, true) => rellenar_rect(
                    pixmap,
                    x + pos,
                    y + h - bb,
                    seg,
                    bb,
                    borde.color,
                    caja.opacidad,
                ),
                (1, false) => rellenar_rect(
                    pixmap,
                    x + w - br,
                    y + pos,
                    br,
                    seg,
                    borde.color,
                    caja.opacidad,
                ),
                _ => rellenar_rect(pixmap, x, y + pos, bl, seg, borde.color, caja.opacidad),
            }
            pos += paso;
        }
    }
}

fn mezclar_texto(pixmap: &mut Pixmap, x: i32, y: i32, color: Color, opacidad: f32, cobertura: f32) {
    let ancho = pixmap.width() as i32;
    let alto = pixmap.height() as i32;
    if x < 0 || y < 0 || x >= ancho || y >= alto || cobertura <= 0.0 {
        return;
    }
    let sa = (color.a * opacidad * cobertura).clamp(0.0, 1.0);
    if sa <= 0.0 {
        return;
    }
    let idx = ((y * ancho + x) * 4) as usize;
    let datos = pixmap.data_mut();
    let inv = 1.0 - sa;
    let sr = (color.r as f32 / 255.0) * sa;
    let sg = (color.g as f32 / 255.0) * sa;
    let sb = (color.b as f32 / 255.0) * sa;
    let dr = datos[idx] as f32 / 255.0;
    let dg = datos[idx + 1] as f32 / 255.0;
    let db = datos[idx + 2] as f32 / 255.0;
    let da = datos[idx + 3] as f32 / 255.0;
    datos[idx] = ((sr + dr * inv).clamp(0.0, 1.0) * 255.0).round() as u8;
    datos[idx + 1] = ((sg + dg * inv).clamp(0.0, 1.0) * 255.0).round() as u8;
    datos[idx + 2] = ((sb + db * inv).clamp(0.0, 1.0) * 255.0).round() as u8;
    datos[idx + 3] = ((sa + da * inv).clamp(0.0, 1.0) * 255.0).round() as u8;
}

fn pintar_texto(pixmap: &mut Pixmap, t: &TextoPintado) {
    // Fondo inline (si el fragmento viene de un elemento inline con background).
    if let Some(fondo) = t.estilo.fondo {
        rellenar_rect(pixmap, t.x, t.line_top, t.ancho, t.line_h, fondo, t.opacidad);
    }
    if t.texto.is_empty() || t.estilo.color.a <= 0.0 {
        return;
    }
    let fuente = fuente_para(&t.estilo.font_family, t.estilo.font_weight, t.estilo.font_italic);
    let scale = escala_px(fuente, t.estilo.font_size);
    let scaled = fuente.as_scaled(scale);
    let mut pen_x = t.x;
    let mut previa: Option<GlyphId> = None;
    for c in t.texto.chars() {
        let id = fuente.glyph_id(c);
        if let Some(p) = previa {
            pen_x += scaled.kern(p, id);
        }
        if !c.is_whitespace() {
            let glifo = id.with_scale_and_position(scale, point(pen_x, t.baseline));
            if let Some(contorno) = fuente.outline_glyph(glifo) {
                let bounds = contorno.px_bounds();
                let x0 = bounds.min.x as i32;
                let y0 = bounds.min.y as i32;
                contorno.draw(|gx, gy, cov| {
                    mezclar_texto(pixmap, x0 + gx as i32, y0 + gy as i32, t.estilo.color, t.opacidad, cov);
                });
            }
        }
        pen_x += scaled.h_advance(id);
        previa = Some(id);
    }
    let grosor = (t.estilo.font_size * 0.06).round().clamp(1.0, 8.0);
    if t.estilo.subrayado {
        let y = (t.baseline + t.estilo.font_size * 0.11).round();
        rellenar_rect(pixmap, t.x, y, t.ancho, grosor, t.estilo.color, t.opacidad);
    }
    if t.estilo.tachado {
        let y = (t.baseline - t.estilo.font_size * 0.30).round();
        rellenar_rect(pixmap, t.x, y, t.ancho, grosor, t.estilo.color, t.opacidad);
    }
}

fn pintar_caja(pixmap: &mut Pixmap, caja: &Caja) {
    if caja.ancho > 0.0 && caja.alto > 0.0 {
        if let Some(fondo) = caja.fondo {
            if caja.radio > 0.25 {
                rellenar_redondeado(
                    pixmap,
                    caja.x,
                    caja.y,
                    caja.ancho,
                    caja.alto,
                    caja.radio,
                    fondo,
                    caja.opacidad,
                );
            } else {
                rellenar_rect(pixmap, caja.x, caja.y, caja.ancho, caja.alto, fondo, caja.opacidad);
            }
        }
        pintar_bordes(pixmap, caja);
    }
    for hijo in &caja.contenido {
        match hijo {
            Contenido::Caja(c) => pintar_caja(pixmap, c),
            Contenido::Texto(t) => pintar_texto(pixmap, t),
        }
    }
}

/// Pinta la caja raiz sobre un lienzo del tamano pedido.
/// `fondo_canvas` se pinta primero en todo el lienzo (blanco por defecto).
pub fn pintar(pagina: &Caja, ancho: u32, alto: u32, fondo_canvas: Color) -> Result<Pixmap, String> {
    let mut pixmap = Pixmap::new(ancho, alto).ok_or_else(|| {
        format!("dimensiones de imagen invalidas: {}x{}", ancho, alto)
    })?;
    // Lienzo blanco opaco por defecto.
    rellenar_rect(
        &mut pixmap,
        0.0,
        0.0,
        ancho as f32,
        alto as f32,
        Color::new(255, 255, 255),
        1.0,
    );
    if !(fondo_canvas.r == 255 && fondo_canvas.g == 255 && fondo_canvas.b == 255 && fondo_canvas.a >= 1.0) {
        rellenar_rect(
            &mut pixmap,
            0.0,
            0.0,
            ancho as f32,
            alto as f32,
            fondo_canvas,
            1.0,
        );
    }
    pintar_caja(&mut pixmap, pagina);
    Ok(pixmap)
}

/// Dibuja un unico texto en un `Pixmap` (utilidad para pruebas y depuracion).
pub fn dibujar_texto_simple(
    pixmap: &mut Pixmap,
    texto: &str,
    x: f32,
    baseline: f32,
    estilo: &Estilo,
) {
    let mut copia = estilo.clone();
    copia.subrayado = false;
    copia.tachado = false;
    copia.fondo = None;
    let ancho = ancho_texto(texto, &copia);
    let t = TextoPintado {
        texto: texto.to_string(),
        x,
        line_top: baseline - estilo.font_size,
        line_h: estilo.font_size * 1.2,
        baseline,
        ancho,
        estilo: copia,
        opacidad: 1.0,
    };
    pintar_texto(pixmap, &t);
}

/// Ayuda para pruebas: comprueba que se pueden cargar las fuentes del sistema.
pub fn fuentes_disponibles() -> bool {
    std::panic::catch_unwind(|| {
        let _ = fuentes();
    })
    .is_ok()
}

#[allow(dead_code)]
fn _usar_tipo(_: BordeLado) {}
