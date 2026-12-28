# Terbrowser/libs — librerías base adaptadas

Copias locales de las librerías Rust de Servo que el motor usa, traídas para
poder **leerlas y modificarlas** al servicio del motor y de Rango. El motor
(`../motor/Cargo.toml`) ya las enlaza por ruta (`path = "../libs/..."`), de modo
que cualquier cambio aquí entra directo en el motor.

## Contenido

| Carpeta | Versión | Origen | Licencia |
|---|---|---|---|
| `html5ever` | 0.38.0 | crates.io `html5ever` (proyecto servo/html5ever) | MIT / Apache-2.0 |
| `markup5ever` | 0.38.0 | crates.io `markup5ever` | MIT / Apache-2.0 |
| `markup5ever_rcdom` | 0.38.0+unofficial | crates.io `markup5ever_rcdom` | MIT / Apache-2.0 |
| `xml5ever` | 0.38.0 | crates.io `xml5ever` | MIT / Apache-2.0 |
| `cssparser` | 0.38.0 | crates.io `cssparser` (proyecto servo/rust-cssparser) | MPL-2.0 |
| `cssparser-macros` | 0.7.1 | crates.io `cssparser-macros` | MPL-2.0 |
| `selectors` | 0.41.0 | crates.io `selectors` (proyecto servo/stylo) | MPL-2.0 |
| `precomputed-hash` | 0.1.1 | crates.io `precomputed-hash` | MIT |
| `servo_arc` | 0.5.0 | crates.io `servo_arc` | MIT / Apache-2.0 |

Se conservan los archivos de licencia de cada crate. Las copias vienen del
registro local de crates.io (mismas versiones que ya compilaban en
`motor/Cargo.lock`), sin `target/` ni historiales git.

## Uso real por el motor (verificado en disco, 2026-12-28)

Qué archivo de `motor/src/` consume cada librería vendorizada hoy:

| Librería | Archivo del motor que la usa | Para qué |
|---|---|---|
| `html5ever` | `motor/src/dom.rs` | Parseo de HTML a DOM con `parse_document` + `RcDom`. |
| `markup5ever` | `dom.rs`, `css.rs`, `style.rs`, `layout.rs`, `selector.rs` | Tipos base compartidos (`QualName`, `local_name!`, utilidades) que llegan vía `html5ever`/`rcdom`; el motor no la importa por su nombre. |
| `markup5ever_rcdom` | `dom.rs`, `css.rs`, `style.rs`, `layout.rs`, `selector.rs` (y `lib.rs` consume el árbol vía `dom::`) | El DOM en memoria (`RcDom`, `Handle`, `NodeData`): estructura, estilos, layout y casado de selectores trabajan sobre él. |
| `xml5ever` | — (ninguno) | Vendorizada como dependencia de `markup5ever_rcdom` (single instance); reservada para un futuro soporte XML. |
| `cssparser` | `css.rs`, `selector.rs` | Parseo de hojas y atributos `style` (`StyleSheetParser`, `RuleBodyParser`, `Token`), colores (`parse_hash_color`, `parse_named_color`) y serialización de selectores (`ToCss`). |
| `cssparser-macros` | — (ninguno) | Dependencia procedimental de `cssparser` (vendorizada por single instance). |
| `selectors` | `css.rs`, `selector.rs` | `SelectorList::parse` en `css.rs` (parseo de selectores de reglas); `SelectorImpl` + `Element` + `matches_selector` en `selector.rs` (casado contra el DOM). |
| `precomputed-hash` | `selector.rs` | `PrecomputedHash` sobre `Handle`, requerido por la implementación de `selectors::Element`. |
| `servo_arc` | — (ninguno) | Dependencia de `selectors` (vendorizada por single instance). |

## Adaptación al motor y Rango (Ciclo 2)

**Estado al momento de cerrar esta documentación (2026-12-28 ~16:19, DOC-003):
pendiente de entrega.** La tarea TB-006 (Desarrollador Secundario) aún no ha
entregado: `git status` está limpio en `Terbrowser/libs/**` y se mantiene la
regla del vendorizado inicial — solo cambios de `Cargo.toml`, ningún archivo
Rust de las libs modificado todavía.

Lo que este README registrará cuando la adaptación llegue:

- Qué archivos de cada crate se tocan y por qué (límites, puntos de extensión
  para `[min: X | max: Y]`, ganchos de estilo).
- Si aparece código nuevo del motor que enlace `xml5ever` o `servo_arc` por su
  nombre, se actualiza la tabla de arriba.
- Paridad de pruebas: la modificación no puede romper `cargo test --offline`
  (motor 31+1, rango 37).

## Cambios hechos al vendorizar (2026-12-28)

Solo en `Cargo.toml`, para que todas las piezas compartan la misma instancia de
cada crate (sin copias duplicadas del registro):

- `html5ever` → `markup5ever` por ruta `../markup5ever`.
- `markup5ever_rcdom` → `html5ever`, `markup5ever` y `xml5ever` por ruta.
- `xml5ever` → `markup5ever` por ruta.
- `selectors` → `cssparser`, `precomputed-hash` y `servo_arc` por ruta.
- `cssparser` → `cssparser-macros` por ruta.
- `motor/Cargo.toml` → `html5ever`, `markup5ever_rcdom`, `cssparser`, `selectors` y `precomputed-hash` por ruta.

Ningún código Rust fue modificado todavía; la adaptación de código empieza en el
Ciclo 2 (TB-006).

## Verificación

- `cd ../motor && cargo test --offline` → 31 passed + 1 doctest al vendorizar
  (44 passed + 1 doctest tras TB-005 del Ciclo 2, 2026-12-28).
- `cargo run --offline --bin terbrowser -- ../ejemplos/hola.html -o /tmp/hola.png`
  y `python3 ../verificar.py /tmp/hola.png` → PASA (igual con `estilos.html`).
