#!/usr/bin/env python3
"""Dibuja ascua.png: 10 x 10 fotogramas de 64 x 64 px sobre fondo verde puro.

Uso: python3 generar_ascua.py   (necesita Pillow)
"""
from pathlib import Path
from PIL import Image, ImageDraw

L = 64
VERDE = (0, 255, 0, 255)
BORDE = (30, 22, 44, 255)
CAPUCHA = [(24, 84, 98), (36, 122, 134), (78, 170, 172)]
# Estos tres tonos exactos los cambia el juego según el parámetro "color".
TUNICA = [(170, 97, 50), (243, 139, 71), (248, 180, 135)]
PIEL = [(214, 160, 128), (246, 208, 176)]
PANTALON = [(52, 46, 84), (76, 68, 116)]
BOTA = [(88, 50, 60), (128, 76, 78)]
LUZ = [(255, 176, 40), (255, 226, 110), (255, 250, 214)]
OJO = (34, 26, 50)


def c(rgb):
    return (*rgb, 255)


class Lienzo:
    def __init__(self):
        self.img = Image.new("RGBA", (L, L), (0, 0, 0, 0))
        self.d = ImageDraw.Draw(self.img)

    def elipse(self, x, y, rx, ry, col):
        self.d.ellipse([round(x - rx), round(y - ry), round(x + rx), round(y + ry)], fill=c(col))

    def linea(self, p, q, ancho, col):
        self.d.line([tuple(map(round, p)), tuple(map(round, q))], fill=c(col), width=ancho)

    def poli(self, puntos, col):
        self.d.polygon([tuple(map(round, p)) for p in puntos], fill=c(col))

    def contorno(self):
        """Rodea la figura con una línea oscura de un píxel."""
        a = self.img.load()
        nueva = self.img.copy()
        n = nueva.load()
        for y in range(L):
            for x in range(L):
                if a[x, y][3] == 0 and any(
                    0 <= x + i < L and 0 <= y + j < L and a[x + i, y + j][3]
                    for i, j in ((1, 0), (-1, 0), (0, 1), (0, -1))
                ):
                    n[x, y] = BORDE
        self.img = nueva
        self.d = ImageDraw.Draw(nueva)


def pierna(z, x, pie, sombra):
    px, py = pie
    z.linea((x, 46), (px, 53 + py), 5, PANTALON[0 if sombra else 1])
    z.elipse(px, 55 + py, 3.4, 2.4, BOTA[0 if sombra else 1])


def brazo(z, hombro, mano, sombra):
    z.linea(hombro, mano, 4, TUNICA[0 if sombra else 1])
    z.elipse(*mano, 2.2, 2.2, PIEL[0 if sombra else 1])


def farol(z, x, y, brillo=0):
    z.linea((x, y + 11), (x + 1, y + 4), 2, CAPUCHA[0])
    z.elipse(x + 1, y + 2, 3 + brillo, 3 + brillo, LUZ[0])
    z.elipse(x + 1, y + 2, 1.6 + brillo, 1.6 + brillo, LUZ[1])
    z.elipse(x, y + 1, 0.6, 0.6, LUZ[2])


def figura(vista="f", y=0, cab=(0, 0), manos=((-11, 46), (11, 46)), pies=((-4, 0), (4, 0)),
           ojos="abiertos", brillo=0, efecto=None, giro=0, bajar=0):
    """Manos: x respecto al centro, e y absoluta. Pies: x, y respecto al suelo."""
    if vista == "i":
        return figura("d", y, cab, manos, pies, ojos, brillo, efecto, giro, bajar).transpose(
            Image.Transpose.FLIP_LEFT_RIGHT)
    z, m = Lienzo(), 32
    lado = vista == "d"
    (ix, iy), (dx, dy) = manos
    hombro_i = (m + (-1 if lado else -7), 38 + y)
    hombro_d = (m + (1 if lado else 7), 38 + y)
    pierna(z, m + (0 if lado else -4), (m + pies[0][0], pies[0][1]), True)
    pierna(z, m + (0 if lado else 4), (m + pies[1][0], pies[1][1]), lado is False and vista == "b")
    if lado:
        brazo(z, hombro_i, (m + ix, iy + y), True)
    # Túnica, con cinturón
    a = 6 if lado else 8
    z.poli([(m - a + 1, 35 + y), (m + a - 1, 35 + y), (m + a + 1, 49 + y), (m - a - 1, 49 + y)], TUNICA[1])
    z.poli([(m - a + 1, 35 + y), (m - a + 4, 35 + y), (m - a + 3, 49 + y), (m - a - 1, 49 + y)], TUNICA[0])
    z.linea((m + a - 3, 37 + y), (m + a - 2, 42 + y), 2, TUNICA[2])
    z.linea((m - a, 44 + y), (m + a, 44 + y), 2, BOTA[0])
    if vista == "f":
        z.elipse(m, 44 + y, 1.4, 1.4, LUZ[1])
    if not lado:
        brazo(z, hombro_i, (m + ix, iy + y), True)
        brazo(z, hombro_d, (m + dx, dy + y), False)
    # Cabeza: capucha con punta y cara
    hx, hy = m + cab[0], 24 + y + cab[1]
    farol(z, hx + (-3 if lado else 0), hy - 21, brillo)
    z.elipse(hx, hy, 13, 12, CAPUCHA[1])
    z.elipse(hx - 4, hy + 5, 8, 6, CAPUCHA[0])
    z.elipse(hx, hy - 1, 12, 10, CAPUCHA[1])
    z.elipse(hx + 4, hy - 7, 4, 2, CAPUCHA[2])
    if vista == "f":
        z.elipse(hx, hy + 3, 9, 7, PIEL[1])
        z.linea((hx - 6, hy + 9), (hx + 6, hy + 9), 2, PIEL[0])
        caras = [hx - 4, hx + 4]
    elif lado:
        z.elipse(hx + 6, hy + 3, 6, 6, PIEL[1])
        z.linea((hx + 2, hy + 8), (hx + 9, hy + 8), 2, PIEL[0])
        caras = [hx + 8]
    else:
        z.linea((hx, hy - 9), (hx, hy + 8), 2, CAPUCHA[0])
        caras = []
    for ox in caras:
        if ojos == "abiertos":
            z.d.rectangle([ox - 1, hy + 1, ox + 1, hy + 5], fill=c(OJO))
            z.d.point((ox + 1, hy + 2), fill=(255, 255, 255, 255))
        elif ojos == "dolor":
            z.linea((ox - 2, hy + 1), (ox + 1, hy + 3), 1, OJO)
            z.linea((ox - 2, hy + 5), (ox + 1, hy + 3), 1, OJO)
        else:
            z.linea((ox - 2, hy + 4), (ox + 2, hy + 4), 1, OJO)
    if lado:
        brazo(z, hombro_d, (m + dx, dy + y), False)
    z.contorno()
    if giro:
        z.img = z.img.rotate(giro, Image.Resampling.NEAREST, center=(32, 40))
    if bajar:
        base = Image.new("RGBA", (L, L), (0, 0, 0, 0))
        base.paste(z.img, (0, bajar))
        z.img = base
    z.d = ImageDraw.Draw(z.img)
    if efecto:
        tipo, ex, ey, r = efecto
        if tipo == "orbe":
            z.elipse(ex, ey, r + 2, r + 2, LUZ[0])
            z.elipse(ex, ey, r, r, LUZ[1])
            z.elipse(ex, ey, r * 0.5, r * 0.5, LUZ[2])
        elif tipo == "chispas":
            for i, j in ((-1, -1), (1, -1), (-1, 1), (1, 1), (0, -1.5), (0, 1.5), (1.5, 0), (-1.5, 0)):
                z.elipse(ex + i * r, ey + j * r, 1, 1, LUZ[1])
        elif tipo == "rayo":
            z.poli([(ex, ey - 2), (ex + r, ey - 6), (ex + r, ey + 6), (ex, ey + 2)], LUZ[0])
            z.poli([(ex, ey - 1), (ex + r, ey - 3), (ex + r, ey + 3), (ex, ey + 1)], LUZ[2])
        elif tipo == "golpe":
            z.linea((ex - 2, ey - r), (ex + 2, ey - r // 2), 2, LUZ[2])
            z.linea((ex + 3, ey), (ex + 7, ey), 2, LUZ[2])
            z.linea((ex - 2, ey + r), (ex + 2, ey + r // 2), 2, LUZ[2])
    return z.img


def zancada(vista, paso, corre):
    """paso: -1 y 1 son las dos zancadas; 0, el cruce de las piernas."""
    k = 1.5 if corre else 1
    y = (-3 if corre else -1) if paso == 0 else 0
    if vista in "id":
        s = 7 * k * paso
        alto = 5 * k
        pies = ((-s, -3 if paso < 0 else 0), (s, -3 if paso > 0 else 0)) if paso else ((-2, -4), (1, 0))
        if corre:
            manos = ((s, 42 - abs(s) / 4), (-s, 42 - abs(s) / 4)) if paso else ((4, 43), (-4, 43))
        else:
            manos = ((s * 0.9, 45), (-s * 0.9, 45)) if paso else ((2, 46), (-1, 46))
        return figura(vista, y, (3 if corre else 0, 1 if corre else 0), manos, pies)
    sube = -4 * k
    pies = ((-4, sube if paso < 0 else 0), (4, sube if paso > 0 else 0))
    m = 42 if corre else 45
    manos = ((-11, m - 4 * paso * k), (11, m + 4 * paso * k))
    return figura(vista, y, (paso, 1 if corre else 0), manos, pies)


def ambos(tanda):
    return tanda("d") + tanda("i")


def onda(fase, vista):
    """Bola de luz que crece y deja estela."""
    z, radio = Lienzo(), (6, 10, 15)[fase]
    for i, col in enumerate(LUZ):
        k = radio * (1 - 0.3 * i)
        z.poli([(32 - k * 1.7, 32), (32, 32 - k), (32, 32 + k)], col)
        z.elipse(32 + radio * 0.2, 32, k, k, col)
    return z.img if vista == "d" else z.img.transpose(Image.Transpose.FLIP_LEFT_RIGHT)


def filas():
    f = figura
    # 1: quieta; de frente (4), de espaldas (2), izquierda (2) y derecha (2)
    lat = ((-1, 46), (2, 46))
    plat = ((-2, 0), (2, 0))
    yield [f(), f(cab=(0, 1)), f(cab=(0, 1), ojos="cerrados"), f(brillo=1),
           f("b"), f("b", cab=(0, 1)),
           f("i", manos=lat, pies=plat), f("i", cab=(0, 1), manos=lat, pies=plat),
           f("d", manos=lat, pies=plat), f("d", cab=(0, 1), manos=lat, pies=plat)]
    # 2 y 3: andar y correr; frente (3), espaldas (3), izquierda (2) y derecha (2)
    for corre in (False, True):
        yield [zancada(v, p, corre) for v, p in
               [("f", -1), ("f", 0), ("f", 1), ("b", -1), ("b", 0), ("b", 1),
                ("i", -1), ("i", 1), ("d", -1), ("d", 1)]]
    # 4: salto; impulso, despegue, vuelo, caída y aterrizaje, a la derecha y a la izquierda
    for v in "di":
        tanda = [
            f(v, y=4, cab=(2, 1), manos=((-8, 42), (-5, 44)), pies=((-4, 0), (4, 0))),
            f(v, cab=(2, 0), manos=((-6, 40), (9, 31)), pies=((-8, -1), (3, 0))),
            f(v, cab=(1, 0), manos=((-9, 37), (10, 34)), pies=((-10, -5), (8, -5))),
            f(v, manos=((-9, 36), (10, 38)), pies=((-5, -3), (7, -1))),
            f(v, y=4, cab=(2, 1), manos=((-7, 44), (8, 45)), pies=((-5, 0), (5, 0)), ojos="cerrados")]
        saltos = tanda if v == "d" else saltos + tanda
    yield saltos
    # 5 a 8: golpes, patadas, carga y descarga; cada fila, a la derecha y a la izquierda
    g = ((-5, 0), (5, 0))
    junto = ((6, 42), (9, 42))
    yield ambos(lambda v: [
        f(v, manos=((5, 40), (8, 40)), pies=g), f(v, manos=((3, 41), (18, 38)), pies=g),
        f(v, manos=((3, 41), (20, 38)), pies=g, efecto=("golpe", 54, 38, 6)),
        f(v, manos=((20, 38), (4, 41)), pies=g, efecto=("golpe", 54, 38, 6)),
        f(v, manos=((5, 41), (9, 41)), pies=g)])
    yield ambos(lambda v: [
        f(v, manos=((-4, 41), (6, 40)), pies=((-3, 0), (6, -6))),
        f(v, cab=(-3, 0), manos=((-7, 42), (5, 39)), pies=((-3, 0), (17, -9))),
        f(v, cab=(-3, 0), manos=((-7, 42), (5, 39)), pies=((-3, 0), (19, -12)), efecto=("golpe", 54, 43, 6)),
        f(v, cab=(-4, 1), manos=((-9, 40), (3, 40)), pies=((-2, 0), (20, -15)), efecto=("golpe", 55, 40, 5)),
        f(v, manos=((-4, 42), (6, 41)), pies=((-3, 0), (6, -3)))])
    yield ambos(lambda v: [
        f(v, y=n % 2, manos=junto, pies=g, ojos="cerrados", brillo=min(n, 2), efecto=("orbe", 41, 42, n + 1))
        for n in range(5)])
    yield ambos(lambda v: [
        f(v, cab=(-1, 0), manos=((12, 39), (15, 40)), pies=g, brillo=1),
        f(v, manos=((8, 42), (11, 43)), pies=g), *[onda(n, v) for n in range(3)]])
    # 9: caída al quedarse sin vida, a la derecha y a la izquierda
    caida = [
        f("d", cab=(-3, 0), manos=((-8, 38), (-2, 40)), ojos="dolor", pies=g),
        f("d", manos=((-10, 36), (8, 34)), ojos="dolor", giro=30, bajar=2),
        f("d", manos=((-8, 38), (8, 36)), ojos="dolor", giro=60, bajar=6),
        f("d", manos=((-4, 42), (5, 42)), ojos="dolor", giro=90, bajar=9),
        f("d", manos=((-4, 42), (5, 42)), ojos="cerrados", giro=90, bajar=9)]
    # Tumbada ocupa más hacia un lado: se centra.
    for i in (2, 3, 4):
        centrada = Image.new("RGBA", caida[i].size)
        centrada.paste(caida[i], (6, 0))
        caida[i] = centrada
    yield caida + [c.transpose(Image.Transpose.FLIP_LEFT_RIGHT) for c in caida]
    # 10: trepar, saludar y desmayo
    yield [f("b", manos=((-10, 26), (10, 38)), pies=((-4, 0), (4, -5))), f("b", y=-1, manos=((-10, 32), (10, 32)), pies=((-4, -2), (4, -2))),
           f("b", manos=((-10, 38), (10, 26)), pies=((-4, -5), (4, 0))),
           f(manos=((-11, 46), (15, 30))), f(manos=((-11, 46), (18, 25))), f(manos=((-11, 46), (14, 24)), ojos="cerrados"),
           f(ojos="dolor", y=2), f(ojos="cerrados", y=5, cab=(0, 3), pies=((-6, 0), (6, 0))),
           f("i", manos=lat, ojos="cerrados", giro=-60, bajar=6), f("i", manos=lat, ojos="cerrados", giro=-90, bajar=6)]


hoja = Image.new("RGBA", (L * 10, L * 10), VERDE)
total = 0
for fila, imagenes in enumerate(filas()):
    assert len(imagenes) == 10, (fila + 1, len(imagenes))
    for col, img in enumerate(imagenes):
        hoja.paste(img, (col * L, fila * L), img)
        total += 1
assert total == 100
hoja.convert("RGB").save(Path(__file__).with_name("ascua.png"))
