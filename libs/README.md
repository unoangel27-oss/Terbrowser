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
Ciclo 2.

## Verificación

- `cd ../motor && cargo test --offline` → 31 passed + 1 doctest.
- `cargo run --offline --bin terbrowser -- ../ejemplos/hola.html -o /tmp/hola.png`
  y `python3 ../verificar.py /tmp/hola.png` → PASA (igual con `estilos.html`).
