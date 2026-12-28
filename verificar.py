#!/usr/bin/env python3
"""Verifica el PNG generado por el motor de Terbrowser para el hito 'Hola mundo'.

Uso:
    python3 Terbrowser/verificar.py ruta/al/rendimiento.png

Comprueba dimensiones, que la imagen no este vacia, que haya pixeles de texto
distintos del fondo y que los bordes del texto tengan contraste nylonado (nitido).
Imprime PASA o REBOTA y devuelve 0 o 1.
"""

import argparse
from collections import Counter
import os
import sys

from PIL import Image


def luminancia(rgb):
    r, g, b = rgb
    return 0.299 * r + 0.587 * g + 0.114 * b


def distancia_color(a, b):
    return max(abs(a[0] - b[0]), abs(a[1] - b[1]), abs(a[2] - b[2]))


def cargar_imagen(ruta):
    if not os.path.isfile(ruta):
        raise ValueError("no existe el archivo: " + ruta)
    with Image.open(ruta) as img:
        if img.format != "PNG":
            raise ValueError("el archivo no es PNG (formato: " + str(img.format) + ")")
        img.verify()
    with Image.open(ruta) as img:
        rgba = img.convert("RGBA")
        # Si hay transparencia, se compone sobre blanco para medir contraste real.
        if rgba.getchannel("A").getextrema()[0] < 255:
            fondo = Image.new("RGBA", rgba.size, (255, 255, 255, 255))
            rgba = Image.alpha_composite(fondo, rgba)
        return rgba.convert("RGB")


def medir(img, umbral_fondo, min_contraste):
    ancho, alto = img.size
    pixeles = img.load()
    colores = Counter(img.getdata())
    fondo, veces_fondo = colores.most_common(1)[0]
    total = ancho * alto

    texto = 0
    min_x, min_y, max_x, max_y = ancho, alto, -1, -1
    for y in range(alto):
        for x in range(ancho):
            if distancia_color(pixeles[x, y], fondo) >= umbral_fondo:
                texto += 1
                if x < min_x:
                    min_x = x
                if x > max_x:
                    max_x = x
                if y < min_y:
                    min_y = y
                if y > max_y:
                    max_y = y

    # Bordes nitidos: saltos fuertes de luminancia entre pixeles vecinos,
    # con al menos un pixel perteneciente al texto.
    bordes_totales = 0
    bordes_fuertes = 0
    salto_maximo = 0.0
    for y in range(alto):
        for x in range(ancho):
            actual = pixeles[x, y]
            for nx, ny in ((x + 1, y), (x, y + 1)):
                if nx >= ancho or ny >= alto:
                    continue
                vecino = pixeles[nx, ny]
                salto = abs(luminancia(actual) - luminancia(vecino))
                if salto < 6.0:
                    continue
                bordes_totales += 1
                if salto > salto_maximo:
                    salto_maximo = salto
                if salto >= min_contraste and (
                    distancia_color(actual, fondo) >= umbral_fondo
                    or distancia_color(vecino, fondo) >= umbral_fondo
                ):
                    bordes_fuertes += 1

    return {
        "ancho": ancho,
        "alto": alto,
        "colores_distintos": len(colores),
        "fondo": fondo,
        "fraccion_fondo": veces_fondo / total,
        "pixeles_texto": texto,
        "fraccion_texto": texto / total,
        "caja_texto": (min_x, min_y, max_x, max_y) if texto else None,
        "bordes_totales": bordes_totales,
        "bordes_fuertes": bordes_fuertes,
        "nitidez": bordes_fuertes / bordes_totales if bordes_totales else 0.0,
        "salto_maximo": salto_maximo,
    }


def main():
    parser = argparse.ArgumentParser(description="Verifica un PNG renderizado por Terbrowser")
    parser.add_argument("png", nargs="?", default="hola.png", help="ruta al PNG (por defecto: hola.png)")
    parser.add_argument("--min-ancho", type=int, default=64)
    parser.add_argument("--min-alto", type=int, default=64)
    parser.add_argument("--min-texto", type=int, default=40)
    parser.add_argument("--umbral-fondo", type=int, default=30)
    parser.add_argument("--min-contraste", type=int, default=60)
    parser.add_argument("--min-bordes", type=int, default=20)
    parser.add_argument("--min-nitidez", type=float, default=0.30)
    args = parser.parse_args()

    print("Verificando: " + args.png)
    try:
        img = cargar_imagen(args.png)
        m = medir(img, args.umbral_fondo, args.min_contraste)
    except Exception as error:
        print("[FALLO] lectura: " + str(error))
        print("REBOTA")
        return 1

    fallos = []

    def linea(nombre, ok, detalle):
        estado = "OK" if ok else "FALLO"
        print("[{}] {}: {}".format(estado, nombre, detalle))
        if not ok:
            fallos.append(nombre)

    dimensiones_ok = m["ancho"] >= args.min_ancho and m["alto"] >= args.min_alto
    linea(
        "dimensiones",
        dimensiones_ok,
        "{}x{} (minimo {}x{})".format(m["ancho"], m["alto"], args.min_ancho, args.min_alto),
    )

    no_vacio = m["colores_distintos"] > 1 and m["fraccion_fondo"] < 0.995
    linea(
        "imagen no vacia",
        no_vacio,
        "{} colores distintos, fondo #{:02x}{:02x}{:02x} ({:.1%})".format(
            m["colores_distintos"], *m["fondo"], m["fraccion_fondo"]
        ),
    )

    texto_ok = m["pixeles_texto"] >= args.min_texto and m["fraccion_texto"] >= 0.001
    linea(
        "pixeles de texto",
        texto_ok,
        "{} pixeles ({:.2%}), caja {}".format(m["pixeles_texto"], m["fraccion_texto"], m["caja_texto"]),
    )

    nitidez_ok = (
        m["bordes_fuertes"] >= args.min_bordes
        and m["nitidez"] >= args.min_nitidez
        and m["salto_maximo"] >= args.min_contraste
    )
    linea(
        "bordes nitidos",
        nitidez_ok,
        "{} bordes fuertes de {} transiciones ({:.0%}), salto maximo {:.0f}".format(
            m["bordes_fuertes"], m["bordes_totales"], m["nitidez"], m["salto_maximo"]
        ),
    )

    if fallos:
        print("REBOTA (" + ", ".join(fallos) + ")")
        return 1
    print("PASA")
    return 0


if __name__ == "__main__":
    sys.exit(main())
