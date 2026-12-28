# Arquitectura de Núcleo TEA

Cómo encajan **Terbrowser** (motor + Rango + empaquetador), **Tessel** y **Aster**; flujo desde HTML/CSS/JS hasta píxeles RGBA nítidos y binario por sistema (AppImage en Linux primero).

> Última actualización: 2026-12-28 — módulos, líneas y pruebas verificados contra el disco.

---

## Flujo real del motor hoy (Ciclo 1)

```mermaid
flowchart LR
    A[HTML + CSS] --> B[dom.rs: html5ever + rcdom]
    B --> C[css.rs: cssparser, hojas style e inline]
    C --> D[selector.rs: selectors sobre rcdom]
    D --> E[style.rs: cascada, herencia y estilos calculados]
    E -->|Color y Catalogo de Rango| F[rango/: calculo por rangos]
    E --> G[layout.rs: arbol de cajas en pixeles]
    G --> H[paint.rs: ab_glyph + tiny-skia, CPU]
    H --> I[Pixmap RGBA -> PNG]
    I --> J[verificar.py: PASA o REBOTA]
    H -.-> K[.rscene y AppImage: pendientes]
    K -.-> L[Tessel y Aster: fases posteriores]
```

---

## Terbrowser: motor + Rango + empaquetador

**`Terbrowser/rango/` — motor de cálculo por rangos (código real, 1.103 líneas, 37 pruebas)**
- `Rango`: min/max, `valor(porcentaje)`, `porcentaje(valor)`, `limitar(valor)`, `interpolar(v, a, b)`.
- `parsear_rango` para `[min: X | max: Y]`.
- `Propiedad`, `Valor`, `Unidad` (px, em, rem, %, vw, vh, deg, s, fr, etc.; soporta `calc()` básico).
- `Color`: hex, rgb, rgba, hsl, hsla, nombres CSS + interpolación lineal.
- `Catalogo`: propiedades con rango por defecto (width, height, font-size, pos-x, pos-y, velocidad, opacity, blur, rotate, colores).
- Único binario: `demo`. **No dibuja, no navega, no guarda estado.** Es una librería de cálculo puro.

**`Terbrowser/motor/` — motor web en CPU (crate `terbrowser-motor` v0.1.0, 4.192 líneas, 31 pruebas + 1 doctest)**

Módulos reales:

| Archivo | Responsabilidad |
|---------|-----------------|
| `src/lib.rs` | API pública: `render(html, ancho, alto) -> Result<Pixmap, String>`, `render_png`, `render_archivo`. Orquesta DOM → estilos → layout → pintado y elige el fondo del lienzo (`html` o `body`, blanco por defecto). |
| `src/dom.rs` | Parseo HTML con `html5ever` y `markup5ever_rcdom`; utilidades sobre `Handle` (padre, hijos, atributos, búsqueda, recorrido, texto). |
| `src/css.rs` | Parseo de hojas `<style>` y atributos `style=""` con `cssparser`; tipos `Hoja`, `Declaracion`, `Largo`, `UnidadLargo` y `ValorCss`. |
| `src/selector.rs` | Implementa `SelectorImpl` y `Parser` de `selectors` sobre rcdom; `parsear_lista`, `especificidad_coincidente`, `Elem`. |
| `src/style.rs` | Cascada (hojas + inline + hoja del navegador), herencia y estilos calculados (`Estilo`); `calcular_estilos`, `estilos_documento`, `estilo_de`. Usa `rango::Color` y `rango::Catalogo`. |
| `src/layout.rs` | Árbol de cajas (`Caja`, `Rect`, `TextoPintado`): flujo de bloque con colapso de márgenes verticales, flujo inline con ajuste de línea, `width`/`height`/`min`/`max`, `padding`, `border`, `margin`, `display`, alineación, `white-space`, `<br>` y `pre`. |
| `src/paint.rs` | Rasterizado: fondos, bordes y texto con cobertura analítica; `ab_glyph` para glifos y `tiny-skia` para rectángulos y bordes. Carga fuentes DejaVu y Liberation del sistema (panics si no encuentra ninguna). |
| `src/bin/terbrowser.rs` | CLI `terbrowser <archivo.html> [-o salida.png] [--width N] [--height N]`; 800x600 por defecto; `-h/--help`. |

Dependencias en `Cargo.toml`: `rango` (ruta local), `html5ever`, `markup5ever_rcdom`, `cssparser`, `selectors`, `ab_glyph`, `tiny-skia`, `base64`, `precomputed-hash`. `base64` está declarada pero sin uso.

Límites actuales del motor:
- Sin JavaScript.
- Sin serialización a `.rscene` ni empaquetador AppImage (pendientes).
- Renderizado solo en CPU (sin GPU OpenGL/Vulkan; fase posterior).
- `flex`/`grid` se tratan como bloque; sin floats ni posición absoluta.
- `!important` por origen y rangos `[min: X | max: Y]` en CSS aún no conectados (TB-005).

**`Terbrowser/ejemplos/` — ejemplos reales del hito**
- `ejemplos/hola.html`: "Hola mundo" con `<style>` embebido.
- `ejemplos/estilos.html`: título, párrafo y cajas roja, azul y verde.

**`Terbrowser/verificar.py` — verificación del PNG**
- Requiere Pillow. Comprueba dimensiones mínimas, imagen no vacía, píxeles de texto y bordes nítidos; imprime `PASA` o `REBOTA`.

---

## Tessel: terminal embebible

- Carpeta vacía hoy.
- **Protocolo:** base = Kitty (v0.32.2 instalada), extendido para contenido nítido.
- Entra **solo** cuando Terbrowser ejecuta y empaqueta binarios:
  - Terbrowser entrega binario → Tessel lo inyecta y ejecuta.
- Mensajes del protocolo (imágenes, regiones, texto, entrada) **pendientes** en `CONTRATOS.md` sección 3.
- No entra en Aster.

---

## Aster: navegador web local

- Objetivo a largo plazo. Hoy solo README.
- Tendrá Terbrowser dentro; Tessel **no** entra aquí.
- Sin datos en servidores; interfaz personalizable con HTML.

---

## Fronteras y contratos oficiales

Ver `../informacion-agentes/CONTRATOS.md`:

- **Responsabilidad de cada repo** (sección 1): qué produce cada uno y qué no debe duplicar.
- **Entradas y salidas** (sección 2): decisiones confirmadas (protocolo Tessel = Kitty extendido; entrega = 1 binario/sistema; renderizado GPU con fallback CPU; Rango = solo Terbrowser; librerías base clonadas y adaptadas).
- **Protocolo y formatos compartidos** (sección 3): pendientes.
- **Garantías y límites** (sección 4): pendientes.
- **Regla de cambio** (sección 5): nadie rompe una interfaz en silencio; propuesta en tabla → firma Director → Integrador toca el pegamento.

---

## Estado actual verificado (2026-12-28)

| Repo | Estado | Líneas reales |
|------|--------|---------------|
| Terbrowser/rango | Código real + 37 pruebas | 1.103 |
| Terbrowser/motor | Funcional en CPU; 31 pruebas + 1 doctest; hito "Hola mundo" | 4.192 |
| Terbrowser/ejemplos + verificar.py | 2 ejemplos HTML + script de verificación | 2 HTML + 180 |
| Tessel | Vacío (en desarrollo TS-001 por el Desarrollador Autosuficiente) | 0 |
| Aster | Solo README | 0 |

Verificación en disco: `motor` 31 passed + 1 doctest; `rango` 37 passed. `hola.html` en 800x600 → 5.445 píxeles de texto, 2.376 bordes fuertes de 3.702 transiciones (64 %), `verificar.py` imprime `PASA`. `estilos.html` en 800x600 también imprime `PASA`.

---

## Próximos hitos

1. **TB-005:** corregir `!important` por origen y conectar `[min: X | max: Y]` en CSS del motor.
2. **TB-004 / Ciclo 2:** integrar motor + Tessel + ejemplo; binario → Tessel lo inyecta y ejecuta.
3. **Posteriores:** escena `.rscene`, empaquetador AppImage, renderizado GPU.
4. **Aster (cuando el ecosistema madure).**
