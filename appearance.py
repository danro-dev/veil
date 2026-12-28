import ctypes
import re
import tomllib
from pathlib import Path

from material_color_utilities import Variant, theme_from_color, theme_from_image
from PIL import Image

CONFIG = Path(__file__).with_name("config.toml")
RANGES = {"size": (22, 64), "gap": (0, 24), "margin": (0, 120),
          "radius": (0, 64), "opacity": (0.45, 1)}
SCHEMES = {name.lower(): getattr(Variant, name) for name in
           ("EXPRESSIVE", "VIBRANT", "TONALSPOT", "MONOCHROME")}


def read_config(path=CONFIG):
    data = tomllib.loads(path.read_text(encoding="utf-8-sig"))
    for key, (lo, hi) in RANGES.items():
        value = data[key]
        if (type(value) not in (float, int) or not lo <= value <= hi
                or (key != "opacity" and type(value) != int)):
            raise ValueError(key)
    for key in ("motion", "clock", "dark", "wallpaper"):
        if type(data[key]) != bool:
            raise ValueError(key)
    if not re.fullmatch("#[0-9a-fA-F]{6}", data["seed"]) or data["scheme"] not in SCHEMES:
        raise ValueError("seed / scheme")
    if not isinstance(data["pinned"], list) or not all(
        isinstance(x, str) and x.lower().endswith(".exe") for x in data["pinned"]
    ):
        raise ValueError("pinned")
    return data


def wallpaper():
    buf = ctypes.create_unicode_buffer(32768)
    ctypes.windll.user32.SystemParametersInfoW(0x73, len(buf), buf, 0)
    path = Path(buf.value)
    try:
        if buf.value and path.is_file():
            return str(path), path.stat().st_mtime_ns
    except OSError:
        pass
    return "", 0


def palette(config, path):
    opts = dict(variant=SCHEMES[config["scheme"]], contrast_level=0.05)
    theme = None
    if path and config["wallpaper"]:
        try:
            with Image.open(path) as image:
                image.thumbnail((160, 160))
                theme = theme_from_image(image.convert("RGB"), contrast=0.05, variant=opts["variant"])
        except (OSError, ValueError, Image.DecompressionBombError):
            pass
    if theme is None:
        theme = theme_from_color(config["seed"], **opts)
    colors = theme.schemes.dark if config["dark"] else theme.schemes.light
    return {k: getattr(colors, k) for k in (
        "surface_container", "surface_container_highest", "primary", "on_primary",
        "on_surface", "outline_variant", "secondary_container", "on_secondary_container")}
