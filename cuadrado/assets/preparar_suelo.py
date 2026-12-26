#!/usr/bin/env python3
"""Saca de texturas/suelo.png la baldosa que se repite y la guarda en suelo.jpg.

El original es una vista previa: varias copias de la baldosa, con un rótulo en la
esquina y una luz que cae en diagonal. Aquí se recorta una copia, se iguala la luz y
se funden los bordes con la copia vecina, que no encaja al píxel.

Uso: python3 preparar_suelo.py
"""
from pathlib import Path

import numpy as np
from PIL import Image

AQUI = Path(__file__).resolve().parent
ORIGEN = AQUI.parent.parent / "texturas" / "suelo.png"
LADO = 513  # lo que tarda en repetirse, medido por correlación
MARGEN = 32  # píxeles en los que se funde con la vecina
DESDE = 1000  # lejos del rótulo

imagen = np.asarray(Image.open(ORIGEN).convert("RGB")).astype(float)
total = LADO + MARGEN
trozo = imagen[DESDE:DESDE + total, DESDE:DESDE + total]

# La luz es un plano inclinado: se divide por el que mejor encaja.
y, x = np.mgrid[0:total, 0:total] / total
base = np.stack([np.ones(total * total), x.ravel(), y.ravel()], axis=1)
plano = np.linalg.lstsq(base, trozo.reshape(-1, 3), rcond=None)[0]
trozo = trozo / (base @ plano).reshape(trozo.shape) * imagen.mean(axis=(0, 1))

for _ in range(2):  # primero las filas y luego las columnas
    peso = np.linspace(0, 1, MARGEN)[:, None, None]
    trozo[:MARGEN] = trozo[:MARGEN] * peso + trozo[LADO:] * (1 - peso)
    trozo = trozo[:LADO].transpose(1, 0, 2)

Image.fromarray(trozo.clip(0, 255).round().astype("uint8")).save(
    AQUI / "suelo.jpg", quality=92, subsampling=0
)
