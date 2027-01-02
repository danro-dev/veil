"""Cuánto gastan VEIL, sus fondos y Windows al componerlos.

    python consumo.py <veil.exe> <carpeta> <segundos> [--en-pantalla] [--video archivo] [caso...]

Abre una copia aislada por caso y suma, por programa, el procesador, la memoria propia y la placa de
video. «Windows» es dwm.exe, que difumina lo que hay detrás del cristal: su cuenta solo dice algo con
--en-pantalla, que minimiza las ventanas mientras mide y después las devuelve: espera a que nadie use
el equipo y, si alguien toca el mouse o el teclado, corta. Sin esa opción hay que correrlo con
oculto.py --escenas. La copia que abre no reserva lugar ni toca la barra de Windows.
"""
import ctypes as C
import ctypes.wintypes as W
import json
import os
import pathlib
import re
import subprocess
import sys
import time

pdh = C.WinDLL("pdh")
kernel = C.WinDLL("kernel32", use_last_error=True)
CORES = os.cpu_count()


class Value(C.Structure):
    _fields_ = [("status", W.DWORD), ("value", C.c_double)]


class Item(C.Structure):
    _fields_ = [("name", W.LPWSTR), ("value", Value)]


pdh.PdhAddEnglishCounterW.argtypes = [C.c_void_p, W.LPCWSTR, C.c_void_p, C.POINTER(C.c_void_p)]
pdh.PdhCollectQueryData.argtypes = [C.c_void_p]
pdh.PdhGetFormattedCounterArrayW.argtypes = [
    C.c_void_p, W.DWORD, C.POINTER(W.DWORD), C.POINTER(W.DWORD), C.c_void_p]


class Counters:
    """Contadores de Windows con comodines: cada uno devuelve {instancia: valor}."""

    def __init__(self, **paths):
        self.query = C.c_void_p()
        pdh.PdhOpenQueryW(None, 0, C.byref(self.query))
        self.all = {}
        for key, path in paths.items():
            self.all[key] = C.c_void_p()
            bad = pdh.PdhAddEnglishCounterW(self.query, path, None, C.byref(self.all[key]))
            if bad:
                sys.exit(f"Windows no da {path}: {bad & 0xFFFFFFFF:#x}")
        self.collect()

    def collect(self):
        pdh.PdhCollectQueryData(self.query)

    def read(self, key):
        size, count = W.DWORD(), W.DWORD()
        pdh.PdhGetFormattedCounterArrayW(self.all[key], 0x8200, C.byref(size), C.byref(count), None)
        if not size.value:
            return []
        data = C.create_string_buffer(size.value)
        if pdh.PdhGetFormattedCounterArrayW(
                self.all[key], 0x8200, C.byref(size), C.byref(count), data):
            return []
        items = C.cast(data, C.POINTER(Item))
        # Un mismo nombre puede venir repetido: se devuelve la lista entera.
        return [(items[i].name, items[i].value.value) for i in range(count.value)]


class Entry(C.Structure):
    _fields_ = [("size", W.DWORD), ("usage", W.DWORD), ("pid", W.DWORD), ("heap", C.c_size_t)]
    _fields_ += [("module", W.DWORD), ("threads", W.DWORD), ("parent", W.DWORD)]
    _fields_ += [("priority", W.LONG), ("flags", W.DWORD), ("name", W.WCHAR * 260)]


def processes():
    kernel.CreateToolhelp32Snapshot.restype = W.HANDLE
    snap = W.HANDLE(kernel.CreateToolhelp32Snapshot(2, 0))
    e, out = Entry(size=C.sizeof(Entry)), {}
    ok = kernel.Process32FirstW(snap, C.byref(e))
    while ok:
        out[e.pid] = (e.parent, e.name.lower())
        ok = kernel.Process32NextW(snap, C.byref(e))
    kernel.CloseHandle(snap)
    return out


def family(root):
    """El proceso y sus descendientes, más dwm.exe, con el grupo de cada uno."""
    every, out = processes(), {root: "veil"}
    grown = True
    while grown:
        grown = False
        for pid, (parent, name) in every.items():
            if pid not in out and parent in out and parent != 0:
                out[pid] = "veil" if name == "veil.exe" else "fondo"
                grown = True
    out.update({p: "windows" for p, (_, n) in every.items() if n == "dwm.exe"})
    return out


class Input(C.Structure):
    _fields_ = [("size", W.UINT), ("time", W.DWORD)]


def last_input():
    i = Input(size=C.sizeof(Input))
    C.windll.user32.GetLastInputInfo(C.byref(i))
    return i.time


class Busy(Exception):
    """Volvió la persona: la pantalla es suya."""


def wait(seconds, since):
    end = time.time() + seconds
    while time.time() < end:
        if since is not None and last_input() != since:
            raise Busy
        time.sleep(0.1)


QUIET = ["reserve_bar = false", "dock_reserve = false", "replace_taskbar = false", "tray = false",
         "updates = false"]
KINDS = ["clock", "calendar", "music", "system", "weather", "agenda", "pet", "volume"]
LIVELY = [("clock", 'design = "wall"\nseconds = true'), ("clock", 'design = "nixie"\nseconds = true')]


def config(scene, widgets, video):
    """La configuración de fábrica con lo del caso."""
    # Una versión anterior no entiende ajustes nuevos: con VEIL_CONFIG va la configuración de la suya.
    base = os.environ.get("VEIL_CONFIG") or pathlib.Path(__file__).parents[4] / "config.example.toml"
    text = pathlib.Path(base).read_text(encoding="utf-8")
    for line in QUIET + ['place = "icons"', 'battery = "run"', f'active = "{scene or ""}"']:
        key = line.split(" = ")[0]
        text, n = re.subn(rf"(?m)^{key} = .*$", lambda _: line, text, count=1)
        assert n, key
    more = []
    if scene == "video":
        more += ["[scenes.options.video]", f"archivo = {json.dumps(video)}"]
    for i, kind in enumerate(widgets):
        kind, options = kind if isinstance(kind, tuple) else (kind, "")
        more += ["[[desk]]", f'id = "w{i}"', f'kind = "{kind}"']
        more += [f"cell = [{i % 4 * 4}, {i // 4 * 4}]", 'size = "medium"']
        if options:
            more += ["[desk.options]", options]
    return text + "\n" + "\n".join(more) + "\n"


# Una ventana cualquiera encima del dock: es como está el equipo la mayor parte del día.
OVER = ("import tkinter as t; r = t.Tk(); r.title('Ventana de prueba');"
        "r.geometry(f'{r.winfo_screenwidth() - 60}x{r.winfo_screenheight() - 90}+20+40');"
        "r.mainloop()")
CASES = {
    "solo": (None, []),
    "tapado": (None, []),
    "sistema": (None, ["system"]),
    "widgets": (None, KINDS),
    "segundos": (None, LIVELY),
    "video": ("video", []),
    "video+sistema": ("video", ["system"]),
    "video+widgets": ("video", KINDS),
    "constelacion": ("constelacion", []),
    "constelacion+widgets": ("constelacion", KINDS),
    "aurora": ("aurora", []),
    "aurora+widgets": ("aurora", KINDS),
}


def measure(exe, folder, seconds, name, real, video, since):
    # Cualquier otra escena vale por su nombre, con «+widgets» o sin nada. Detrás de «~» van ajustes
    # sueltos, para comparar: constelacion~material="solid"~saturation=1.0
    name, *changes = name.split("~")
    other, _, more = name.partition("+")
    scene, widgets = CASES.get(name) or (other, KINDS if more else [])
    place = folder / f"{name.replace('+', '-')}-{os.getpid()}-{len(list(folder.glob('*')))}"
    place.mkdir(parents=True)
    text = config(scene, widgets, video)
    for line in changes:
        text, n = re.subn(rf"(?m)^{line.split('=')[0]} = .*$", lambda _: line, text, count=1)
        assert n, line
    (place / "config.toml").write_text(text, encoding="utf-8")
    warm = 9 if scene else 5
    args = [str(exe), "--aislado", str(place), "--medir", str(int(seconds + warm + 20))]
    p = subprocess.Popen(args + ["--en-pantalla"] * real,
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    over = name == "tapado" and subprocess.Popen([sys.executable, "-c", OVER])
    try:
        wait(warm, since)
        who = family(p.pid)
        counters = Counters(cpu=r"\Process V2(*)\% Processor Time",
                            memory=r"\Process V2(*)\Working Set - Private",
                            gpu=r"\GPU Engine(*)\Utilization Percentage")
        wait(1, since)
        rows, end = [], time.time() + seconds
        while time.time() < end:
            wait(1, since)
            counters.collect()
            row = {}
            for key, text in counters.read("cpu"):
                group = who.get(int(key.rsplit(":", 1)[1])) if ":" in key else None
                if group:
                    row[group, "cpu"] = row.get((group, "cpu"), 0) + text / CORES
            for key, text in counters.read("memory"):
                group = who.get(int(key.rsplit(":", 1)[1])) if ":" in key else None
                if group:
                    row[group, "mb"] = row.get((group, "mb"), 0) + text / 2**20
            for key, text in counters.read("gpu"):
                group = who.get(int(key.split("_")[1]))
                if group:
                    kind = "gpu" if "engtype_3D" in key else "decodifica"
                    row[group, kind] = row.get((group, kind), 0) + text
            rows.append(row)
        alive = p.poll() is None
    finally:
        for own in (p, over):
            if own:
                own.kill()
                own.wait()
    out = {}
    for key in {k for r in rows for k in r}:
        seen = sorted(r.get(key, 0) for r in rows)
        # La mediana no se deja llevar por lo que haga otro programa un segundo. VEIL trabaja de a
        # ratos: ahí cuenta el promedio.
        mean = key == ("veil", "cpu")
        out[key] = sum(seen) / len(seen) if mean else seen[len(seen) // 2]
    return out if alive else None


def main():
    args = sys.argv[1:]
    real = "--en-pantalla" in args
    video = ""
    if "--video" in args:
        i = args.index("--video")
        video = str(pathlib.Path(args[i + 1]).resolve())
        del args[i:i + 2]
    args = [a for a in args if a != "--en-pantalla"]
    exe, folder, seconds = pathlib.Path(args[0]), pathlib.Path(args[1]).resolve(), float(args[2])
    names = args[3:] or list(CASES)
    shell = "(New-Object -ComObject Shell.Application)."
    since = None
    if real:
        calm = time.time()
        while (kernel.GetTickCount() - last_input()) & 0xFFFFFFFF < 45_000:
            if time.time() - calm > 1500:
                sys.exit("El equipo estuvo en uso todo el rato: no medí nada")
            time.sleep(1)
        subprocess.run(["powershell", "-NoProfile", "-Command", shell + "MinimizeAll()"], check=True)
        since = last_input()
    print(f"{'caso':22}{'procesador %':>28}{'placa de video %':>30}{'memoria MB':>18}")
    print(f"{'':22}{'veil':>8}{'fondo':>10}{'windows':>10}{'veil':>8}{'fondo':>8}{'decod.':>7}"
          f"{'windows':>9}{'veil':>8}{'fondo':>8}")
    try:
        for name in names:
            r = measure(exe, folder, seconds, name, real, video, since)
            if r is None:
                print(f"{name:22}VEIL se cerró antes de terminar", flush=True)
                continue
            g = lambda a, b: r.get((a, b), 0)
            print(f"{name:22}{g('veil', 'cpu'):8.2f}{g('fondo', 'cpu'):10.2f}{g('windows', 'cpu'):10.2f}"
                  f"{g('veil', 'gpu'):8.1f}{g('fondo', 'gpu'):8.1f}"
                  f"{g('fondo', 'decodifica'):7.1f}{g('windows', 'gpu'):9.1f}"
                  f"{g('veil', 'mb'):8.0f}{g('fondo', 'mb'):8.0f}", flush=True)
    except Busy:
        print("Cortado: volvieron a usar el equipo", flush=True)
    finally:
        if real:
            subprocess.run(["powershell", "-NoProfile", "-Command", shell + "UndoMinimizeALL()"])


main()
