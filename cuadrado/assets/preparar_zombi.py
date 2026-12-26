#!/usr/bin/env python3
"""Recorta la hoja de los enemigos y la ordena como la espera el juego.

Uso: python3 preparar_zombi.py ../../texturas/humanoid-enemy-action-spritesheet.png
Escribe zombi.png (10 x 10 fotogramas de 160 px, con transparencia). Solo rellena las
filas que usan los enemigos: quieto, andar, correr, golpear y caer. La referencia no
tiene vista de espaldas: sale de guerrera.png con los colores apagados.
Necesita Pillow y numpy.
"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageOps

L, SUELO, ESCALA = 160, 145, 0.61
# Tono verdoso, para distinguirlos de la guerrera: cuánto queda de rojo, verde y azul.
TONO = (0.80, 1.0, 0.76)
AQUI = Path(__file__).parent
hoja = Image.open(sys.argv[1]).convert("RGB")

# (izquierda, arriba, derecha, abajo) de cada figura; abajo es el suelo.
ANDAR = [(17, 94, 156, 294), (836, 94, 972, 294)]
FRENTE = [(32, 396, 155, 599), (363, 396, 483, 599), (856, 396, 975, 599)]
QUIETO = (36, 685, 141, 888)
DANO = [(200, 688, 334, 885), (378, 698, 527, 885)]
CAIDO = (532, 794, 778, 888)
GOLPE = [(24, 964, 175, 1159), (218, 972, 390, 1158), (422, 974, 600, 1158)]


def figura(caja):
    """Recorta una figura, le quita el fondo blanco que la rodea y la reduce."""
    x0, y0, x1, y1 = caja
    img = hoja.crop((x0 - 4, y0 - 4, x1 + 5, y1 + 5))
    marcada = img.copy()
    # Se rellena desde el borde: así se conserva el blanco de la ropa.
    ImageDraw.floodfill(marcada, (0, 0), (255, 0, 255), thresh=40)
    a = np.asarray(img).astype(float)
    opaco = ~(np.asarray(marcada) == (255, 0, 255)).all(axis=2)
    # Y se quita el fondo encerrado, por ejemplo, entre un brazo y la ropa.
    blanco = Image.fromarray(((a.min(axis=2) >= 238) & opaco).astype("uint8") * 255)
    for y, x in zip(*np.nonzero(np.asarray(blanco))):
        if blanco.getpixel((int(x), int(y))) == 255:
            ImageDraw.floodfill(blanco, (int(x), int(y)), 100)
            zona = np.asarray(blanco) == 100
            if zona.sum() >= 45:
                opaco &= ~zona
            ImageDraw.floodfill(blanco, (int(x), int(y)), 50)
    # Fuera también el cerco claro que queda junto al fondo.
    for _ in range(4):
        lleno = np.pad(opaco, 1)
        dentro = lleno[:-2, 1:-1] & lleno[2:, 1:-1] & lleno[1:-1, :-2] & lleno[1:-1, 2:]
        opaco &= dentro | (a.min(axis=2) < 150)
    rgba = np.dstack([a * opaco[..., None], opaco * 255.0]).round().astype("uint8")
    # Multiplicado por la opacidad, al reducir no asoma el blanco.
    img = Image.fromarray(rgba, "RGBA")
    medida = (round(img.width * ESCALA), round(img.height * ESCALA))
    b = np.asarray(img.resize(medida, Image.Resampling.BOX)).astype(float)
    alfa = b[..., 3:]
    color = np.where(alfa > 127, b[..., :3] * 255 / np.maximum(alfa, 1), 0).clip(0, 255)
    b = np.dstack([color, np.where(alfa > 127, 255, 0)]).astype("uint8")
    img = Image.fromarray(b, "RGBA")
    f = Image.new("RGBA", (L, L))
    f.paste(img, ((L - img.width) // 2, SUELO - img.height + 3))
    return f


def espalda(fila, col):
    """Vista de espaldas de la guerrera, con los tonos fríos y apagados del enemigo."""
    f = Image.open(AQUI / "guerrera.png").crop((col * L, fila * L, (col + 1) * L, (fila + 1) * L))
    a = np.asarray(f).astype(float)
    gris = a[..., :3].mean(axis=2, keepdims=True)
    color = (a[..., :3] * 0.45 + gris * 0.55) * (0.80, 0.84, 0.86)
    return Image.fromarray(np.dstack([color, a[..., 3]]).astype("uint8"), "RGBA")


def verdoso(f):
    a = np.asarray(f).astype(float)
    a[..., :3] *= TONO
    return Image.fromarray(a.astype("uint8"), "RGBA")


def bajar(f, dy):
    m = Image.new("RGBA", f.size)
    m.paste(f, (0, dy))
    return m


def lados(figuras):
    """Las mismas figuras a la derecha y, reflejadas, a la izquierda."""
    return figuras + [ImageOps.mirror(f) for f in figuras]


izquierda = ImageOps.mirror
quieto = figura(QUIETO)
frente = [figura(c) for c in FRENTE]
andar = [figura(c) for c in ANDAR]
dano = [figura(c) for c in DANO]
golpe = [figura(c) for c in GOLPE]
caido = figura(CAIDO)
de_lado = [frente[0], frente[1]]
filas = {
    0: [quieto, bajar(quieto, 1), quieto, bajar(quieto, 1), espalda(0, 4), espalda(0, 5),
        *map(izquierda, de_lado), *de_lado],
    4: lados([golpe[0], golpe[0], golpe[1], golpe[2], golpe[1]]),
    8: lados([dano[0], dano[1], dano[1], caido, caido]),
}
for fila in (1, 2):
    filas[fila] = [*frente, *(espalda(fila, c) for c in (3, 4, 5)), *map(izquierda, andar), *andar]
salida = Image.new("RGBA", (L * 10, L * 10))
for y, fila in filas.items():
    assert len(fila) == 10
    for x, f in enumerate(fila):
        salida.paste(f, (x * L, y * L))
verdoso(salida).save(AQUI / "zombi.png", optimize=True)
