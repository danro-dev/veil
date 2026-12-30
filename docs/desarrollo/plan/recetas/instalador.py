"""Dibuja las dos escenas del instalador: el sol a la vista y el mismo sol detrás del velo.

    python instalador.py

Escribe `assets/instalador/sol.jpg` y `assets/instalador/velo.jpg`. El programa pone la segunda
encima de la primera, recortada por el filo del velo, que se corre mientras instala. Los números
del sol y del filo son los de `src/bin/veil-instalar/art.rs`.
"""
import random

from logo import ROOT, shoot
from PIL import Image

WIDE, HIGH = 860, 500
SUN = 'cx="232" cy="236" r="138"'


def stars():
    draw = random.Random(11)
    dots = []
    for _ in range(46):
        x, y, r = draw.uniform(0, 470), draw.uniform(0, HIGH), draw.uniform(0.4, 1.1)
        # Cerca del sol no se ve ninguna.
        if (x - 232) ** 2 + (y - 236) ** 2 > 215**2:
            dots.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r:.2f}" opacity="{draw.uniform(0.25, 0.8):.2f}"/>')
    return f'<g fill="#fff">{"".join(dots)}</g>'


def scene(glass):
    sky = f'<rect width="{WIDE}" height="{HIGH}" fill="url(#noche)"/>'
    halo = '<circle cx="232" cy="236" r="190" fill="#ff7f7a" opacity=".34" filter="url(#halo)"/>'
    if glass:
        body = f"""{sky}<rect width="{WIDE}" height="{HIGH}" fill="url(#velo)"/>
<circle {SUN} fill="url(#sol)" filter="url(#vidrio)" opacity=".8"/>
<rect width="{WIDE}" height="{HIGH}" fill="url(#calma)"/>"""
    else:
        body = f"{sky}{stars()}{halo}<circle {SUN} fill=\"url(#sol)\"/>"
    soft = 'x="-80%" y="-80%" width="260%" height="260%"'
    return f"""<!doctype html><meta charset=utf8><style>body{{margin:0}}svg{{display:block}}</style>
<svg xmlns="http://www.w3.org/2000/svg" width="{WIDE}" height="{HIGH}" viewBox="0 0 {WIDE} {HIGH}">
<defs>
<linearGradient id="noche" x1="0" y1="0" x2=".3" y2="1"><stop stop-color="#2a1f5e"/><stop offset="1" stop-color="#0f0b27"/></linearGradient>
<linearGradient id="sol" x1=".1" y1="0" x2=".85" y2="1"><stop stop-color="#fff0b8"/><stop offset=".5" stop-color="#ff9f74"/><stop offset="1" stop-color="#ff4f93"/></linearGradient>
<linearGradient id="velo" x1="0" y1="0" x2=".35" y2="1"><stop stop-color="#5a48cf"/><stop offset="1" stop-color="#261a63"/></linearGradient>
<linearGradient id="calma" gradientUnits="userSpaceOnUse" x1="250" y1="0" x2="470" y2="60"><stop stop-color="#1c1445" stop-opacity="0"/><stop offset="1" stop-color="#1c1445" stop-opacity=".94"/></linearGradient>
<filter id="vidrio" {soft}><feGaussianBlur stdDeviation="30"/></filter>
<filter id="halo" {soft}><feGaussianBlur stdDeviation="48"/></filter>
</defs>{body}</svg>"""


def grain(image):
    """Una pizca de ruido: sin ella, los degradados oscuros se ven en escalones."""
    draw = random.Random(7)
    data = bytearray(image.convert("RGB").tobytes())
    for i in range(0, len(data), 3):
        n = draw.choice((-1, 0, 0, 1))
        for c in range(i, i + 3):
            data[c] = max(0, min(255, data[c] + n))
    return Image.frombytes("RGB", image.size, bytes(data))


if __name__ == "__main__":
    folder = ROOT / "assets" / "instalador"
    folder.mkdir(exist_ok=True)
    for name, glass in (("sol", False), ("velo", True)):
        file = folder / f"{name}.jpg"
        grain(shoot(scene(glass), WIDE, HIGH, 2)).save(file, quality=90, subsampling=0, optimize=True)
        print(file.name, file.stat().st_size // 1024, "KB")
