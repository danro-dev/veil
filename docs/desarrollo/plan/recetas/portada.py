"""Arma la portada y las animaciones del README con lo que dibuja VEIL.

    python portada.py <carpeta de capturas> <destino> [en|es]

La carpeta es la que dejan `--preview --aislado <carpeta> --capturas --idioma <en|es>` y otra vez con
`--movimiento`. Las animaciones casi no tienen texto: se hacen una vez, en inglés. El logo sale de
`logo.py`. Necesita Pillow y Edge.
"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

from logo import CUTS, art, shoot

SHOTS, OUT = Path(sys.argv[1]), Path(sys.argv[2])
LANGUAGE = sys.argv[3] if len(sys.argv) > 3 else "en"
LINE = {"en": "Your Windows 11 desktop, your way", "es": "Tu escritorio de Windows 11, a tu manera"}[LANGUAGE]
FONT = "C:/Windows/Fonts/SegUIVar.ttf"

def rounded(size, radius):
    mask = Image.new("L", (size[0] * 2, size[1] * 2))
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size[0] * 2 - 1, size[1] * 2 - 1), radius * 2, fill=255)
    return mask.resize(size, Image.LANCZOS)


def letters(size, weight):
    font = ImageFont.truetype(FONT, size)
    # La letra trae dos ejes: grosor y tamaño óptico.
    font.set_variation_by_axes([weight if axis["maximum"] > 100 else 36 for axis in font.get_variation_axes()])
    return font


def cover():
    """La portada es el logo en grande: el escritorio aparece delante del sol y del velo."""
    w, h = 1600, 900
    veil = "M700 960C840 710 1070 450 1320 286S1560 140 1660 98"
    sun = 'cx="1300" cy="300" r="236"'
    page = f"""<!doctype html><html lang="{LANGUAGE}"><meta charset="utf8"><style>
*{{margin:0;box-sizing:border-box}}
body{{width:{w}px;height:{h}px;overflow:hidden;color:#fff;font-family:"Segoe UI Variable Display","Segoe UI"}}
.todo{{position:relative;width:{w}px;height:{h}px;border-radius:28px;overflow:hidden;background:#17103a}}
.cielo{{position:absolute;inset:0}}
.nombre{{position:absolute;left:250px;top:62px;display:flex;align-items:center;gap:30px}}
.nombre svg{{width:128px;height:128px;filter:drop-shadow(0 0 1px #ffffff80)}}
h1{{font-size:104px;line-height:1;font-weight:700}}
p{{font-size:33px;line-height:1.2;font-weight:500;margin-top:10px;color:#d9d2ff}}
.captura{{position:absolute;left:250px;top:242px;width:1100px;height:619px;border-radius:18px;overflow:hidden;
box-shadow:0 0 0 1.5px #ffffff59,0 44px 90px #0a052399,0 10px 26px #0a052366}}
img{{display:block;width:100%;height:100%}}
</style><div class="todo">
<svg class="cielo" viewBox="0 0 {w} {h}" preserveAspectRatio="none">
<defs>
<linearGradient id="a" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#33267a"/><stop offset="1" stop-color="#120c30"/></linearGradient>
<linearGradient id="b" x1=".1" y1="0" x2=".85" y2="1"><stop stop-color="#fff0b8"/><stop offset=".5" stop-color="#ff9f74"/><stop offset="1" stop-color="#ff4f93"/></linearGradient>
<linearGradient id="c" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#6d59e8"/><stop offset="1" stop-color="#2a1c69"/></linearGradient>
<linearGradient id="d" gradientUnits="userSpaceOnUse" x1="700" y1="0" x2="1600" y2="0"><stop stop-color="#fff" stop-opacity=".1"/><stop offset=".6" stop-color="#fff" stop-opacity=".95"/><stop offset="1" stop-color="#fff" stop-opacity=".3"/></linearGradient>
<clipPath id="e"><path d="{veil}V960Z"/></clipPath><clipPath id="g"><circle {sun}/></clipPath>
<filter id="f" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="46"/></filter>
<filter id="h" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="90"/></filter>
<filter id="i" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="22"/></filter>
</defs>
<rect width="{w}" height="{h}" fill="url(#a)"/>
<circle cx="1300" cy="300" r="310" fill="#ff7f7a" opacity=".4" filter="url(#h)"/>
<circle {sun} fill="url(#b)"/>
<g clip-path="url(#g)"><path d="{veil}V960Z" fill="#a02358" opacity=".5" filter="url(#i)" transform="translate(0 -14)"/></g>
<g clip-path="url(#e)"><rect width="{w}" height="{h}" fill="url(#c)"/><circle {sun} fill="url(#b)" filter="url(#f)" opacity=".86"/></g>
<path d="{veil}" fill="none" stroke="url(#d)" stroke-width="5"/>
</svg>
<div class="nombre">{art(*CUTS[0][1:])}<div><h1>VEIL</h1><p>{LINE}</p></div></div>
<div class="captura"><img src="{(SHOTS / "escritorio.png").resolve().as_uri()}" alt=""></div>
</div></html>"""
    shoot(page, w, h, 2).resize((w, h), Image.LANCZOS).save(OUT / "portada.webp", quality=90, method=6)


def opening(size, at):
    """La V del logo, que se abre de arriba abajo hasta mostrar todo."""
    w, h = size
    mask = Image.new("L", (w // 2, h // 2))
    half = [max(0.0, 0.52 * at - 0.42 * (y / (h // 2)) ** 1.4 * (1 - at)) * (w // 2) for y in range(h // 2)]
    # Debajo de la punta no hay nada que dibujar: un ancho de cero dejaría una línea.
    left = [(w / 4 - v, y) for y, v in enumerate(half) if v > 0.5]
    right = [(w / 4 + v, y) for y, v in enumerate(half) if v > 0.5]
    if len(left) > 1:
        ImageDraw.Draw(mask).polygon(left + right[::-1], fill=255)
    return mask.filter(ImageFilter.GaussianBlur(1)).resize(size, Image.BICUBIC)


def film(frames, times, name, quality):
    """Todas las esquinas van redondeadas y la primera imagen queda aparte, para quien no quiere movimiento."""
    mask = rounded(frames[0].size, 18)
    for frame in frames:
        frame.putalpha(mask)
    frames[0].save(OUT / f"{name}-quieto.webp", quality=88, method=6)
    frames[0].save(
        OUT / f"{name}.webp",
        save_all=True,
        append_images=frames[1:],
        duration=times,
        loop=0,
        quality=quality,
        method=4,
        minimize_size=True,
    )


def themes():
    order = ("noche", "rosa", "liquido", "coquette", "horizonte", "algodon", "neon", "matcha")
    size, steps = (1120, 630), 9
    shots = [Image.open(SHOTS / f"tema-{t}.png").convert("RGB").resize(size, Image.LANCZOS) for t in order]
    frames, times = [], []
    for i, shot in enumerate(shots):
        frames.append(shot.convert("RGBA"))
        times.append(1500)
        for step in range(1, steps):
            t = step / steps
            mask = opening(size, t * t * (3 - 2 * t))
            frames.append(Image.composite(shots[(i + 1) % len(shots)], shot, mask).convert("RGBA"))
            times.append(45)
    film(frames, times, "temas", 74)


def dock():
    frames = [Image.open(f).convert("RGBA") for f in sorted(SHOTS.glob("dock-*.png"))]
    film(frames, [33] * (len(frames) - 1) + [900], "dock", 80)


def scenes(root):
    """Los fondos de fábrica, con la vista que trae cada uno."""
    names = {
        "sakura": ("Cherry blossom", "Cerezo en flor"),
        "neon": ("Neon", "Neón"),
        "galaxia": ("Galaxy", "Galaxia"),
        "mar": ("Open sea", "Mar abierto"),
        "ventana": ("Rainy window", "Ventana con lluvia"),
        "vidrio": ("Liquid glass", "Vidrio líquido"),
        "nieve": ("Snowy cabin", "Refugio en la nieve"),
        "cielo": ("Living sky", "Cielo vivo"),
        "nubes": ("Cotton clouds", "Nubes de algodón"),
        "luciernagas": ("Fireflies", "Luciérnagas"),
        "seda": ("Silk", "Seda"),
        "ascii": ("Veil of letters", "Velo de letras"),
        "aurora": ("Aurora", "Aurora"),
        "lluvia": ("Rain", "Lluvia"),
        "constelacion": ("Constellation", "Constelación"),
        "profundidad": ("Depth", "Profundidad"),
        "ondas": ("Waves", "Ondas"),
        "vinilo": ("Vinyl", "Vinilo"),
        "reloj": ("Clock", "Reloj"),
        "video": ("Your video", "Tu video"),
    }
    w, h, gap = 390, 219, 13
    sheet = Image.new("RGBA", (w * 4 + gap * 3, h * 5 + gap * 4))
    font = letters(19, 600)
    for i, (id, both) in enumerate(names.items()):
        name = both[LANGUAGE == "es"]
        view = Image.open(root / id / "vista.jpg").convert("RGB").resize((w, h), Image.LANCZOS).convert("RGBA")
        shade = Image.new("RGBA", (w, h))
        pen = ImageDraw.Draw(shade)
        wide = pen.textlength(name, font=font)
        pen.rounded_rectangle((12, h - 44, 12 + wide + 26, h - 12), 16, fill=(16, 14, 28, 190))
        pen.text((25, h - 28), name, font=font, fill="white", anchor="lm")
        view = Image.alpha_composite(view, shade)
        view.putalpha(rounded((w, h), 16))
        sheet.paste(view, ((w + gap) * (i % 4), (h + gap) * (i // 4)))
    sheet.save(OUT / "escenas.webp", quality=86, method=6)


def shots():
    """Las capturas enteras y la parte de cada una que se lee en el README."""
    details = {
        "buscador": ("buscador", (416, 64, 1080, 675)),
        "controles": ("claro", (800, 0, 1120, 700)),
        "musica": ("musica", (1120, 0, 800, 500)),
        "personalizacion": ("personalizacion", (416, 128, 1080, 675)),
        "reposo": ("reposo", (360, 200, 1200, 750)),
        "widgets": ("escritorio", (0, 0, 960, 600)),
    }
    whole = ("asistente", "buscador", "calendario", "claro", "escritorio", "isla", "musica", "personalizacion", "reposo")
    for name in whole:
        Image.open(SHOTS / f"{name}.png").convert("RGB").save(OUT / f"{name}.webp", quality=92, method=6)
    for name, (source, (x, y, w, h)) in details.items():
        part = Image.open(SHOTS / f"{source}.png").convert("RGB").crop((x, y, x + w, y + h))
        part.save(OUT / f"{name}-detalle.webp", quality=90, method=6)


def pets():
    """Vel y Tul saludando, cada uno en su panel."""
    views = [Image.open(SHOTS / f"{name}.png").convert("RGB").crop((8, 740, 1372, 1380)) for name in ("charla-hola", "charla-hola-gato")]
    w, h, gap = 794, 372, 12
    sheet = Image.new("RGBA", (w * 2 + gap, h))
    for i, view in enumerate(views):
        view = view.resize((w, h), Image.LANCZOS).convert("RGBA")
        view.putalpha(rounded((w, h), 20))
        sheet.paste(view, (i * (w + gap), 0))
    sheet.save(OUT / "mascotas.webp", quality=92, method=6)


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    shots()
    cover()
    scenes(Path(__file__).resolve().parents[4] / "assets" / "escenas")
    if (SHOTS / "charla-hola.png").exists():
        pets()
    if LANGUAGE == "en" and (SHOTS / "tema-noche.png").exists():
        themes()
        dock()
