# Terbrowser

Motor web y empaquetador de aplicaciones. Dibuja HTML, CSS y JS en píxeles RGBA nítidos (no pixel art) con GPU (OpenGL/Vulkan) o CPU si no hay GPU, convierte la aplicación en escenas binarias y entrega un binario por sistema (AppImage en Linux primero; Windows y macOS fuera por ahora).

**Estado: Ciclo 1, hito "Hola mundo" cumplido en CPU.** `motor/` convierte HTML + CSS en un PNG RGBA nítido; `rango/` es la librería de cálculo por rangos. Repo: https://github.com/unoangel27-oss/Terbrowser

> Última actualización: 2026-12-28 — cifras y rutas verificadas contra el disco.

## Qué hace hoy (verificado en disco)

1. **Lee** HTML con `html5ever` + `markup5ever_rcdom` (`motor/src/dom.rs`) y CSS de hojas `<style>` y atributos `style=""` con `cssparser` (`motor/src/css.rs`).
2. **Casa selectores** con la librería `selectors` adaptada al DOM de rcdom (`motor/src/selector.rs`): etiquetas, clases, id, atributos, combinadores y pseudoclases estándar (`:root`, `:empty`, `:nth-child`, `:not()`, `:first-child`, etc.).
3. **Calcula estilos** (`motor/src/style.rs`): cascada hoja + inline + hoja del navegador, herencia y unidades. Los colores usan `rango::Color` y `font-size` se acota con `rango::Catalogo`.
4. **Hace layout** (`motor/src/layout.rs`): flujo de bloque con margenes que colapsan, flujo inline con ajuste de línea, `width`, `height`, `min/max`, `padding`, `border`, `margin`, `display`, alineación y `white-space`.
5. **Pinta** (`motor/src/paint.rs`): fondos, bordes y texto con cobertura analítica (`ab_glyph` + `tiny-skia`), cargando fuentes del sistema (DejaVu / Liberation).
6. **Entrega** un `Pixmap` RGBA y lo codifica como PNG (`motor/src/lib.rs`).

Todavía **no** hay JavaScript, ni serialización a `.rscene`, ni empaquetador AppImage, ni renderizado GPU: son fases posteriores.

## Rango: el motor de cálculo por rangos

Toda propiedad tiene un mínimo y un máximo; el motor calcula lo intermedio. Sirve para color, tamaño, posición, velocidad, opacidad, blur, rotación, etc.

Sintaxis estándar:

```css
font-size: [min: 1px | max: 300px]
```

Un valor al 80 % da `240.2px`. Ejemplo real del demo (`rango/src/bin/demo.rs`):

```rust
let tamaño = Propiedad::desde_declaracion("font-size", "[min: 1px | max: 300px]")?;
let v = tamaño.calcular(0.8); // 240.2px

let a = Color::desde_hex("#ff0000")?;
let b = Color::desde_hex("#0000ff")?;
let medio = Color::interpolar(a, b, 0.5); // #7f007f
```

Rango es **solo cálculo**: no dibuja, no navega, no guarda estado.

### Qué incluye hoy (`rango/`, crate v0.2.0, sin dependencias externas, 37 pruebas)

| Archivo | Contenido |
|---------|-----------|
| `rango/src/lib.rs` | `Rango` (min/max, `valor`, `porcentaje`, `limitar`, `interpolar`) y `parsear_rango` para `[min: X \| max: Y]` |
| `rango/src/propiedad.rs` | `Propiedad`, `Valor` y `Unidad` (px, em, rem, %, vw, vh, deg, s, fr, etc.; soporta `calc()` básico) |
| `rango/src/color.rs` | `Color`: hex, rgb, rgba, hsl, hsla, nombres CSS e interpolación |
| `rango/src/catalogo.rs` | `Catalogo`: propiedades con rango por defecto (width, height, font-size, pos-x, pos-y, velocidad, opacity, blur, rotate, colores) |
| `rango/src/bin/demo.rs` | Demo de cálculo |
| `rango/Cargo.toml` | Crate `rango` v0.2.0, único binario `demo` |

## Motor (`motor/`)

Crate `terbrowser-motor` v0.1.0, librería `motor` + binario CLI `terbrowser`. 8 archivos Rust, ~4.192 líneas, 31 pruebas unitarias + 1 doctest que pasan con `cargo test --offline`.

| Archivo | Contenido |
|---------|-----------|
| `motor/src/lib.rs` | API pública: `render(html, ancho, alto) -> Result<Pixmap, String>`, `render_png`, `render_archivo`; reexporta `tiny_skia::Pixmap` |
| `motor/src/dom.rs` | Parseo HTML con `html5ever` / `markup5ever_rcdom` y utilidades sobre `Handle` |
| `motor/src/css.rs` | Parseo de hojas `<style>` y `style=""` con `cssparser`; tipos `Hoja`, `Declaracion`, `Largo`, `UnidadLargo`, `ValorCss` |
| `motor/src/selector.rs` | `SelectorImpl` / `Element` sobre rcdom para `selectors`; lista de selectores y especificidad |
| `motor/src/style.rs` | Cascada, herencia, estilos calculados (`Estilo`), `estilos_documento`, `estilo_de`; `Color` de Rango y `Catalogo` para `font-size` |
| `motor/src/layout.rs` | Árbol de cajas `Caja`, `Rect`, `TextoPintado`; `construir` calcula geometría en píxeles |
| `motor/src/paint.rs` | Rasterizado con `ab_glyph` y `tiny-skia`; carga fuentes DejaVu/Liberation del sistema |
| `motor/src/bin/terbrowser.rs` | CLI: `terbrowser <archivo.html> [-o salida.png] [--width N] [--height N]` (800x600 por defecto) |
| `motor/Cargo.toml` | Crate `terbrowser-motor` v0.1.0; depende de `rango` (ruta local), `html5ever`, `markup5ever_rcdom`, `cssparser`, `selectors`, `ab_glyph`, `tiny-skia`, `base64` |

Dependencias declaradas: `base64` está en `Cargo.toml` pero aún sin uso en el código.

## Ejemplos y verificación

- `ejemplos/hola.html`: título "Hola mundo" con estilos inline en `<style>`.
- `ejemplos/estilos.html`: título, párrafo y tres cajas de color (roja, azul, verde).
- `verificar.py`: script Python (requiere Pillow) que analiza un PNG y comprueba dimensiones mínimas, que la imagen no esté vacía, píxeles de texto y bordes nítidos. Imprime `PASA` o `REBOTA` y devuelve 0 o 1.

## Cómo compilar y usar

Requisitos: Rust probado con `rustc 1.100.0` / `cargo`; fuentes TrueType DejaVu o Liberation instaladas en el sistema; `python3` con Pillow para `verificar.py`.

```bash
# Librería Rango + sus pruebas
cd Terbrowser/rango
cargo test --offline
cargo run --offline --bin demo

# Motor + CLI + pruebas
cd ../motor
cargo test --offline
cargo build --offline
./target/debug/terbrowser ../ejemplos/hola.html -o /tmp/hola.png
./target/debug/terbrowser ../ejemplos/estilos.html -o /tmp/estilos.png --width 800 --height 600

# Verificación del PNG
python3 ../verificar.py /tmp/hola.png
```

Resultado medido el 2026-12-28: `motor` 31 passed + 1 doctest; `rango` 37 passed. `hola.html` en 800x600 da 5.445 píxeles de texto y 2.376 bordes fuertes de 3.702 transiciones (64 %), `verificar.py` imprime `PASA`. `estilos.html` en 800x600 también imprime `PASA`.

## Pendiente conocido (TB-005, sin bloquear el hito)

- **`!important` por origen:** el parser lo reconoce, pero la cascada ordena `(importante, origen, especificidad, orden)`, así que un `!important` de autor puede perder frente a un selector más específico y no se invierte el origen en las declaraciones importantes.
- **Rangos `[min: X | max: Y]` en CSS:** `css.rs` aún rechaza un bloque `[...]` como valor; Rango se usa hoy para `Color` y para acotar `font-size` al rango fijo 1px..300px. La sintaxis de rangos en propiedades CSS del motor sigue pendiente.
- **`Catalogo::nuevo()`** se construye en cada declaración `font-size`, sin caché.
- **Fuera del hito:** JavaScript, escena `.rscene`, empaquetador AppImage, GPU/OpenGL/Vulkan y layout avanzado (floats, posición absoluta, flex y grid reales; hoy `flex`/`grid` se tratan como bloque).

## Qué NO es Terbrowser

- No es la terminal: eso es **Tessel** (`../Tessel/`), que entra solo cuando Terbrowser ejecuta y empaqueta binarios.
- No es el navegador final: eso es **Aster** (`../Aster/`), que llevará Terbrowser dentro.

Ver `ARQUITECTURA.md` para cómo encaja todo y los contratos en `../informacion-agentes/CONTRATOS.md`.
