# Rango

Última actualización: 2026-12-28 — cifras verificadas contra el disco.

Librería Rust de cálculo por rangos. Cada propiedad tiene un mínimo y un máximo; Rango calcula el valor intermedio (y los colores interpolados). No dibuja, no navega y no guarda estado: solo calcula.

## Idea

Toda propiedad tiene un mínimo y un máximo.
Sintaxis: `[min: VALOR | max: VALOR]`

Ejemplo:
- `font-size: [min: 1px | max: 300px]`
- Un valor al 80% da `240.2px`.

## Qué incluye

Crate `rango` v0.2.0, sin dependencias externas, 1.103 líneas y 37 pruebas.

- `src/lib.rs`: `Rango` (`new`, `valor`, `porcentaje`, `limitar`, `interpolar`) y `parsear_rango` para `[min: X | max: Y]`.
- `src/propiedad.rs`: `Propiedad`, `Valor` y `Unidad` (px, em, rem, %, vw, vh, deg, s, fr, etc.; soporta `calc()` básico).
- `src/color.rs`: `Color` (hex, rgb, rgba, hsl, hsla, nombres CSS) e interpolación.
- `src/catalogo.rs`: `Catalogo` con rutas por defecto para width, height, font-size, pos-x, pos-y, velocidad, opacity, blur, rotate y colores.
- `src/bin/demo.rs`: demo de cálculo (único binario del crate).

## Uso

```bash
cd Terbrowser/rango
cargo test --offline
cargo run --offline --bin demo
```

No existe un binario web ni una salida `.rscene` en este crate. El motor web vive en `../motor/` (crate `terbrowser-motor`) y convierte HTML + CSS en PNG; la salida `.rscene` y el empaquetado quedan pendientes.
