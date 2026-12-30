"""Dibuja el logo de VEIL y vuelve a escribir todo lo que sale de él.

    python logo.py [destino de las pruebas]

Escribe `assets/logo/*.svg`, `assets/logo/logo.png` y `assets/veil.ico`. La marca de un color de
`src/brand.rs` son las curvas que imprime al terminar. Necesita Pillow y Edge.

El dibujo: un sol y, en diagonal, un velo de vidrio que lo tapa a medias. En los tamaños chicos el
sol es más grande y el filo del velo más grueso, para que se sigan leyendo.
"""
import io
import math
import re
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[4]
EDGE = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
TILE = "M256 16C420 16 496 92 496 256S420 496 256 496 16 420 16 256 92 16 256 16Z"
VEIL = "M128 530C156 392 232 288 340 226S470 156 540 128"
# Lo tapado va a media tinta: la marca tiene que leerse con un solo color.
MARK = (
    ("M206.6 398.3A162 162 0 1 1 400.9 171.6C304 212 238 294 206.6 398.3Z", 1.0),
    ("M236.2 404.8C262 316 320 246 413 204.2A162 162 0 0 1 236.2 404.8Z", 0.45),
)
# Desde qué tamaño, radio del sol, desenfoque y grosor del filo.
CUTS = ((65, 146, 26, 6), (33, 152, 22, 11), (0, 164, 17, 17))
SIZES = (16, 20, 24, 32, 40, 48, 64, 256)


def art(r, blur, line):
    sun = f'cx="232" cy="236" r="{r}"'
    soft = 'x="-60%" y="-60%" width="220%" height="220%"'
    shut = VEIL + "V540H128Z"
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
<title>VEIL</title>
<defs>
<linearGradient id="noche" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#2a1f5e"/><stop offset="1" stop-color="#0f0b27"/></linearGradient>
<linearGradient id="sol" x1=".1" y1="0" x2=".85" y2="1"><stop stop-color="#fff0b8"/><stop offset=".5" stop-color="#ff9f74"/><stop offset="1" stop-color="#ff4f93"/></linearGradient>
<linearGradient id="velo" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#6d59e8"/><stop offset="1" stop-color="#2a1c69"/></linearGradient>
<linearGradient id="filo" gradientUnits="userSpaceOnUse" x1="16" y1="0" x2="496" y2="0"><stop stop-color="#fff" stop-opacity=".15"/><stop offset=".5" stop-color="#fff" stop-opacity="{.9 if line < 9 else 1}"/><stop offset="1" stop-color="#fff" stop-opacity=".15"/></linearGradient>
<clipPath id="ficha"><path d="{TILE}"/></clipPath>
<clipPath id="tapado"><path d="{shut}"/></clipPath>
<clipPath id="disco"><circle {sun}/></clipPath>
<filter id="vidrio" {soft}><feGaussianBlur stdDeviation="{blur}"/></filter>
<filter id="halo" {soft}><feGaussianBlur stdDeviation="46"/></filter>
<filter id="sombra" {soft}><feGaussianBlur stdDeviation="12"/></filter>
</defs>
<g clip-path="url(#ficha)">
<path d="{TILE}" fill="url(#noche)"/>
<circle cx="232" cy="236" r="{r + 34}" fill="#ff7f7a" opacity=".42" filter="url(#halo)"/>
<circle {sun} fill="url(#sol)"/>
<g clip-path="url(#disco)"><path d="{shut}" fill="#a02358" opacity=".5" filter="url(#sombra)" transform="translate(0 -8)"/></g>
<g clip-path="url(#tapado)"><path d="{TILE}" fill="url(#velo)"/><circle cx="232" cy="236" r="{r + 2}" fill="url(#sol)" filter="url(#vidrio)" opacity=".86"/></g>
<path d="{VEIL}" fill="none" stroke="url(#filo)" stroke-width="{line}" stroke-linecap="round"/>
</g>
</svg>
"""


def flat():
    paths = "\n".join(f'<path d="{d}"' + (f' opacity="{o}"' if o < 1 else "") + "/>" for d, o in MARK)
    # El lugar justo de la marca, con el aire que lleva una ficha.
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="64 52 384 384" fill="currentColor">\n<title>VEIL</title>\n{paths}\n</svg>\n'


def shoot(page, wide, high, scale=1):
    """Lo que dibuja Edge con una página, con el fondo transparente."""
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        folder = Path(folder)
        file, shot = folder / "pagina.html", folder / "pagina.png"
        file.write_text(page, encoding="utf8")
        subprocess.run(
            [EDGE, "--headless=new", "--disable-gpu", "--hide-scrollbars", f"--user-data-dir={folder / 'edge'}"]
            + ["--default-background-color=00000000", f"--force-device-scale-factor={scale}"]
            + [f"--window-size={wide},{high}", f"--screenshot={shot}", file.as_uri()],
            check=True,
            stderr=subprocess.DEVNULL,
        )
        return Image.open(shot).convert("RGBA").copy()


def render(svg, side=1024):
    style = f"body{{margin:0}}svg{{display:block;width:{side}px;height:{side}px}}"
    return shoot(f"<!doctype html><meta charset=utf8><style>{style}</style>{svg}", side, side)


def png(image):
    out = io.BytesIO()
    image.save(out, "PNG", optimize=True)
    return out.getvalue()


def bitmap(image):
    """Hasta 64 va como mapa de bits, que entienden todos: de abajo arriba y con la máscara vacía."""
    side = image.width
    head = struct.pack("<IiiHHIIiiII", 40, side, side * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    r, g, b, a = image.split()
    rows = Image.merge("RGBA", (b, g, r, a)).transpose(Image.Transpose.FLIP_TOP_BOTTOM).tobytes()
    return head + rows + bytes((side + 31) // 32 * 4 * side)


def smaller(image, side):
    # Con el color ya multiplicado por la transparencia, el borde no se oscurece al reducir.
    return image.convert("RGBa").resize((side, side), Image.LANCZOS).convert("RGBA")


def icon(cuts):
    images = []
    for side in SIZES:
        image = smaller(next(image for least, image in cuts if side >= least), side)
        images.append((side, png(image) if side > 64 else bitmap(image)))
    at, head, body = 6 + 16 * len(images), struct.pack("<HHH", 0, 1, len(images)), b""
    for side, data in images:
        head += struct.pack("<BBBBHHII", side % 256, side % 256, 0, 0, 1, 32, len(data), at + len(body))
        body += data
    return head + body


def arc(x1, y1, r, large, sweep, x2, y2):
    """Un arco de círculo como curvas de Bézier de hasta un cuarto de vuelta."""
    dx, dy = x2 - x1, y2 - y1
    far = math.hypot(dx, dy)
    up = math.sqrt(max(0, r * r - far * far / 4)) * (1 if large == sweep else -1)
    cx, cy = (x1 + x2) / 2 + up * dy / far, (y1 + y2) / 2 - up * dx / far
    a, b = math.atan2(y1 - cy, x1 - cx), math.atan2(y2 - cy, x2 - cx)
    turn = b - a
    if sweep and turn < 0:
        turn += 2 * math.pi
    if not sweep and turn > 0:
        turn -= 2 * math.pi
    parts = math.ceil(abs(turn) / (math.pi / 2) - 1e-6)
    step = turn / parts
    k = 4 / 3 * math.tan(step / 4) * r
    out = []
    for i in range(parts):
        p, q = a + i * step, a + (i + 1) * step
        out.append(
            (cx + r * math.cos(p) - k * math.sin(p), cy + r * math.sin(p) + k * math.cos(p))
            + (cx + r * math.cos(q) + k * math.sin(q), cy + r * math.sin(q) - k * math.cos(q))
            + (cx + r * math.cos(q), cy + r * math.sin(q))
        )
    return out


def curves(path):
    """El trazo en un cuadrado de 100, como lo pide `src/brand.rs`."""
    now, start, out = None, None, []
    for letter, numbers in re.findall(r"([MCAZ])([^MCAZ]*)", path):
        v = [float(n) for n in re.findall(r"-?[\d.]+", numbers)]
        if letter == "M":
            now = start = tuple(v)
        elif letter == "C":
            out.append(tuple(v))
            now = (v[4], v[5])
        elif letter == "A":
            out += arc(*now, v[0], bool(v[3]), bool(v[4]), v[5], v[6])
            now = (v[5], v[6])
    # Centro y radio de la marca, a un cuadrado de 100 con dos de aire.
    place = lambda x, y: (round((x - 256) * 48 / 162 + 50, 1), round((y - 244) * 48 / 162 + 50, 1))
    pairs = lambda c: [n for i in range(0, 6, 2) for n in place(c[i], c[i + 1])]
    return list(place(*start)), [pairs(c) for c in out]


if __name__ == "__main__":
    folder = ROOT / "assets" / "logo"
    folder.mkdir(exist_ok=True)
    arts = [(least, art(r, blur, line)) for least, r, blur, line in CUTS]
    (folder / "logo.svg").write_text(arts[0][1], encoding="utf8", newline="\n")
    (folder / "logo-chico.svg").write_text(arts[-1][1], encoding="utf8", newline="\n")
    (folder / "logo-un-color.svg").write_text(flat(), encoding="utf8", newline="\n")
    cuts = [(least, render(svg)) for least, svg in arts]
    smaller(cuts[0][1], 512).save(folder / "logo.png", optimize=True)
    data = icon(cuts)
    (ROOT / "assets" / "veil.ico").write_bytes(data)
    if len(sys.argv) > 1:
        sheet = Image.new("RGB", (900, 620), "#f1eff6")
        sheet.paste("#15131c", (0, 310, 900, 620))
        for row in (0, 310):
            x = 20
            for side in reversed(SIZES):
                image = smaller(next(image for least, image in cuts if side >= least), side)
                sheet.paste(image, (x, row + 155 - side // 2), image)
                x += side + 26
        sheet.save(Path(sys.argv[1]) / "logo-tamaños.png")
    print(f"veil.ico {len(data) // 1024} KB")
    for path, opacity in MARK:
        print(opacity, *curves(path), sep="\n  ")
