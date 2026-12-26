#!/usr/bin/env python3
"""Recorta la hoja de referencia y la ordena como la espera el juego.

Uso: python3 preparar_guerrera.py ../../texturas/comprehensive-character-action-grid.png
Escribe guerrera.png (10 x 10 fotogramas de 160 px, con transparencia). Solo rellena
las nueve primeras filas, que son las que usa el juego. Necesita Pillow.
"""
import sys
from pathlib import Path
from PIL import Image, ImageOps

L, SUELO = 160, 145
hoja = Image.open(sys.argv[1]).convert("RGBA")
W, H = hoja.size
VACIO = (0, 0, 0, 0)

# (izquierda, arriba, derecha, abajo) y altura del suelo de cada figura usada.
F1 = [(24, 21, 104), (143, 21, 222), (263, 20, 343), (384, 18, 455), (500, 17, 572), (617, 21, 682),
      (735, 20, 801), (846, 18, 910), (950, 16, 1019), (1052, 19, 1124), (1164, 23, 1226)]
F2 = [(26, 164, 97), (144, 164, 211), (263, 163, 324), (371, 163, 453), (495, 163, 560), (606, 162, 676),
      (726, 163, 798), (838, 164, 915), (943, 164, 1016), (1053, 164, 1126), (1159, 164, 1224)]

# Salto: impulso, despegue, vuelo, caída y aterrizaje.
F3 = [((142, 326, 213), 424), ((265, 314, 333), 424), ((486, 311, 559), 418),
      ((825, 318, 895), 424), ((947, 331, 1011), 424)]

# Puñetazos y patadas.
F4 = [((142, 485, 211), 594), ((26, 480, 109), 594), ((134, 636, 221), 739), ((241, 640, 330), 739),
      ((360, 636, 435), 739)]
F5 = [((836, 483, 917), 594), ((248, 481, 339), 588), ((361, 475, 444), 592), ((595, 446, 675), 575),
      ((712, 455, 789), 580)]
# Poder: carga con aura, descarga y tres fases de la onda.
F6 = [((458, 618, 570), 739), ((580, 618, 702), 739), ((843, 618, 952), 743), ((966, 618, 1088), 746),
      ((1116, 618, 1236), 746)]
F7 = [((162, 775, 269), 904), ((405, 775, 541), 904)]
ONDAS = [(879, 820, 925, 869), (784, 774, 877, 906), (271, 770, 381, 910)]

# Caída al quedarse sin vida.
F8 = [((495, 965, 564), 1046), ((595, 964, 678), 1046), ((817, 975, 898), 1045), ((692, 984, 793), 1046),
      ((808, 1156, 923), 1213)]


def quitar(img, vale):
    """Borra, desde los bordes hacia dentro, los píxeles que cumplan `vale`."""
    p, (w, h) = img.load(), img.size
    vistos = set()
    pila = [(x, y) for x in range(w) for y in (0, h - 1)] + [(x, y) for y in range(h) for x in (0, w - 1)]
    while pila:
        x, y = pila.pop()
        if not (0 <= x < w and 0 <= y < h) or (x, y) in vistos:
            continue
        vistos.add((x, y))
        if p[x, y][3] and not vale(p[x, y], y):
            continue
        p[x, y] = VACIO
        pila += [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]


def afinar(img, minimo):
    """Quita del borde los píxeles claros que deja el fondo blanco."""
    p, (w, h) = img.load(), img.size
    borde = [(x, y) for x in range(w) for y in range(h) if p[x, y][3] and min(p[x, y][:3]) >= minimo
             and any(not (0 <= x + i < w and 0 <= y + j < h) or not p[x + i, y + j][3]
                     for i, j in ((1, 0), (-1, 0), (0, 1), (0, -1)))]
    for xy in borde:
        p[xy] = VACIO


def figura(caja, suelo):
    x0, y0, x1 = caja
    img = hoja.crop((x0 - 4, y0 - 4, x1 + 5, suelo + 6))
    alto_sombra = img.height - 14
    quitar(img, lambda c, y: min(c[:3]) >= 232)
    if suelo > 200:  # las figuras de la segunda fila llevan sombra; el juego pone la suya
        quitar(img, lambda c, y: y >= alto_sombra and min(c[:3]) >= 105 and max(c[:3]) - min(c[:3]) < 24
               or min(c[:3]) >= 232)
    afinar(img, 185)
    afinar(img, 215)
    f = Image.new("RGBA", (L, L), VACIO)
    f.paste(img, ((L - img.width) // 2, SUELO - (img.height - 6)))
    return f


def con_aura(caja, suelo):
    """Como `figura`, quitando también el blanco que queda encerrado por el aura."""
    f = figura(caja, suelo)
    p = f.load()
    for x in range(L):
        for y in range(L):
            if p[x, y][3] and min(p[x, y][:3]) >= 249:
                p[x, y] = VACIO
    return f


def onda(caja):
    x0, y0, x1, y1 = caja
    img = hoja.crop((x0, y0, x1 + 1, y1 + 1))
    p = img.load()
    for x in range(img.width):
        for y in range(img.height):
            if min(p[x, y][:3]) >= 244:
                p[x, y] = VACIO
    f = Image.new("RGBA", (L, L), VACIO)
    f.paste(img, ((L - img.width) // 2, (L - img.height) // 2))
    return f


def mover(f, dy):
    m = Image.new("RGBA", f.size, VACIO)
    m.paste(f, (0, dy))
    return m


def paso(f, pie, sube, cuerpo=0):
    """Levanta un pie (-1 izquierdo, 1 derecho), que se esconde tras la túnica."""
    corte, medio = SUELO - 8, L // 2
    pies = f.crop((0, corte, L, L))
    izq, der = pies.crop((0, 0, medio, pies.height)), pies.crop((medio, 0, L, pies.height))
    m = Image.new("RGBA", f.size, VACIO)
    m.paste(izq, (0, corte - (sube if pie < 0 else 0)), izq)
    m.paste(der, (medio, corte - (sube if pie > 0 else 0)), der)
    torso = f.crop((0, 0, L, corte))
    m.paste(torso, (pie, cuerpo), torso)
    return m


espejo = ImageOps.mirror
q = [figura(c, 142) for c in F1]
a = [figura(c, 277) for c in F2]
salto = [figura(c, suelo) for c, suelo in F3]
golpes = [figura(c, suelo) for c, suelo in F4]
patadas = [figura(c, suelo) for c, suelo in F5]
carga = [con_aura(c, suelo) for c, suelo in F6]
descarga = [con_aura(c, suelo) for c, suelo in F7] + [onda(c) for c in ONDAS]
caida = [figura(c, suelo) for c, suelo in F8]
frente = q[3]
filas = [
    [q[0], q[1], q[2], q[3], q[4], q[9], q[6], q[7], espejo(q[6]), espejo(q[7])],
    [paso(frente, -1, 4), mover(frente, -2), paso(frente, 1, 4),
     a[4], mover(a[4], -3), espejo(a[4]),
     espejo(a[3]), espejo(a[0]), a[3], a[0]],
    [paso(frente, -1, 6, 1), mover(frente, -5), paso(frente, 1, 6, 1),
     mover(a[4], 1), mover(a[4], -5), mover(espejo(a[4]), 1),
     espejo(a[9]), espejo(a[1]), a[9], a[1]],
    *[f + [espejo(g) for g in f] for f in (salto, golpes, patadas, carga, descarga, caida)],
]
salida = Image.new("RGBA", (L * 10, L * 10), VACIO)
for y, fila in enumerate(filas):
    assert len(fila) == 10
    for x, f in enumerate(fila):
        salida.paste(f, (x * L, y * L))
salida.save(Path(__file__).with_name("guerrera.png"), optimize=True)
