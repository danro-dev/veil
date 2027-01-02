"""Un escritorio de mentira, con su lista de iconos, para probar qué del ratón le llega a una escena.

    python oculto.py 110 --escenas python -u docs/desarrollo/plan/recetas/escritorio_falso.py <carpeta>

Arma ventanas con las clases de Explorer (Progman, SHELLDLL_DefView, SysListView32), un icono y otro
programa encima. Abre `target/debug/veil-scene.exe` detrás de los iconos y al fondo, y le manda un
puntero inventado: nunca mueve el de verdad. Solo corre en el escritorio oculto, porque en el tuyo
taparía la pantalla. La escena es `tests/escenas/botones`, copiada a la carpeta que se indique.
"""
import ctypes as C
import ctypes.wintypes as W
import json
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")
ROOT = Path(__file__).resolve().parents[4]
user = C.WinDLL("user32", use_last_error=True)
LRESULT = C.c_ssize_t
PROC = C.WINFUNCTYPE(LRESULT, W.HWND, W.UINT, W.WPARAM, W.LPARAM)
user.DefWindowProcW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
user.DefWindowProcW.restype = LRESULT
user.CreateWindowExW.argtypes = [W.DWORD, W.LPCWSTR, W.LPCWSTR, W.DWORD] + [C.c_int] * 4
user.CreateWindowExW.argtypes += [W.HWND, W.HANDLE, W.HANDLE, C.c_void_p]
user.CreateWindowExW.restype = W.HWND
user.SendMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, C.c_void_p]
user.SendMessageW.restype = LRESULT
user.SetWindowPos.argtypes = [W.HWND, W.HWND] + [C.c_int] * 4 + [W.UINT]
POPUP, CHILD, VISIBLE, TOPMOST = 0x80000000, 0x40000000, 0x10000000, 8


class Class(C.Structure):
    _fields_ = [("style", W.UINT), ("proc", PROC), ("a", C.c_int), ("b", C.c_int)]
    _fields_ += [(n, W.HANDLE) for n in ("instance", "icon", "cursor", "back")]
    _fields_ += [("menu", W.LPCWSTR), ("name", W.LPCWSTR)]


class Item(C.Structure):
    _fields_ = [("mask", W.UINT), ("item", C.c_int), ("sub", C.c_int), ("state", W.UINT)]
    _fields_ += [("states", W.UINT), ("text", W.LPCWSTR), ("rest", C.c_int * 16)]


class Desk:
    """El escritorio falso, en su propio hilo para que atienda mensajes."""

    def __init__(self):
        self.ready = threading.Event()
        threading.Thread(target=self.run, daemon=True).start()
        assert self.ready.wait(5)

    def run(self):
        C.WinDLL("comctl32").InitCommonControls()
        self.proc = PROC(lambda *a: user.DefWindowProcW(*a))
        for name in ("Progman", "SHELLDLL_DefView", "WorkerW", "OtroPrograma", "Adorno"):
            c = Class(proc=self.proc, name=name, back=6)
            assert user.RegisterClassW(C.byref(c))

        def make(name, parent=None, at=(0, 0, 1600, 900), extra=0):
            style = VISIBLE | (CHILD if parent else POPUP)
            h = user.CreateWindowExW(extra, name, name, style, *at, parent, None, None, None)
            assert h, name
            return h

        desk = make("Progman")
        icons = make("SysListView32", make("SHELLDLL_DefView", desk))
        make("WorkerW", desk)
        # Lo que otro programa cuelga del escritorio, por encima de los iconos.
        user.SetWindowPos(make("Adorno", desk, (100, 600, 200, 200)), None, 0, 0, 0, 0, 3)
        user.SendMessageW(icons, 0x104D, 0, C.byref(Item(mask=1, text="Papelera")))
        user.SendMessageW(icons, 0x1031, 0, C.byref(W.POINT(40, 40)))
        box = W.RECT()
        user.SendMessageW(icons, 0x100E, 0, C.byref(box))
        self.icon = ((box.left + box.right) // 2, (box.top + box.bottom) // 2)
        # Una lista de la misma clase que la de los iconos, en otro programa.
        other = make("OtroPrograma", None, (800, 400, 300, 300), TOPMOST)
        make("SysListView32", other, (0, 0, 300, 300))
        self.ready.set()
        m = W.MSG()
        while user.GetMessageW(C.byref(m), None, 0, 0) > 0:
            user.DispatchMessageW(C.byref(m))


class Scene:
    def __init__(self, folder, place):
        args = ["--datos", folder / "datos", "--escena", folder / "botones", "--lugar", place]
        exe = ROOT / "target/debug/veil-scene.exe"
        self.child = subprocess.Popen(
            [exe, *args, "--zona", "0,0,1600,900,1", "--desarrollo"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
        )
        self.lines = []
        threading.Thread(target=self.read, daemon=True).start()
        end = time.time() + 30
        while not any('"lista"' in l for l in self.lines):
            assert time.time() < end, f"no abrió: {self.lines}"
            time.sleep(0.05)
        time.sleep(1)

    def read(self):
        for line in self.child.stdout:
            self.lines.append(line.decode("utf-8", "replace"))

    def say(self, **message):
        self.child.stdin.write((json.dumps(message) + "\n").encode())
        self.child.stdin.flush()

    def mouse(self, at, *acts):
        for act in acts:
            self.say(kind="raton", x=at[0], y=at[1], gesto=act, n=120)
            time.sleep(0.05)

    def heard(self, count=0):
        """Lo que contó la página desde la última vez, sin los números. Espera a que haya `count` cosas."""
        start, texts = time.time(), []
        while time.time() < start + 1.2 or (len(texts) < count and time.time() < start + 10):
            time.sleep(0.05)
            lines = [json.loads(l).get("texto") for l in self.lines if l.startswith("{")]
            texts = [t.split()[0] for t in lines if t]
        self.lines = []
        late = time.time() - start
        return texts, f" (tardó {late:.1f} s)" if late > 1.5 else ""


def check(what, scene, want):
    got, late = scene.heard(len(want))
    print(f"{'bien ' if got == want else 'FALLA'} {what}: {got}{late}")
    return got == want


def main(folder):
    user.SetProcessDpiAwarenessContext(C.c_void_p(-4))
    shutil.rmtree(folder, ignore_errors=True)
    shutil.copytree(ROOT / "tests/escenas/botones", folder / "botones")
    sheet = 'format = 1\nid = "botones"\nname = "Botones"\nentry = "tablero.html"\n'
    (folder / "botones/escena.toml").write_text(sheet, encoding="utf-8")
    desk, good = Desk(), True
    empty, other, hung = (500, 300), (900, 500), (200, 700)
    click = ("aprieta", "suelta", "rueda")
    for place in ("icons", "bottom"):
        print(f"== {place}")
        s = Scene(folder, place)
        s.say(kind="interactivo", hasta="clicks", lejos=False)
        s.heard()
        s.mouse(empty, "mueve", *click)
        good &= check("escritorio vacío", s, ["mueve", "aprieta", "suelta", "rueda"])
        s.mouse(desk.icon, "mueve", "aprieta", "suelta")
        good &= check("un icono", s, ["mueve"])
        s.mouse(other, "mueve", *click)
        good &= check("otro programa", s, [])
        s.mouse(hung, "mueve", *click)
        good &= check("un adorno colgado del escritorio", s, [])
        s.say(kind="interactivo", hasta="clicks", lejos=True)
        s.mouse(other, "mueve", *click)
        good &= check("otro programa, mirando lejos", s, ["mueve"])
        s.say(kind="interactivo", hasta="clicks", lejos=False)
        s.mouse(empty, "mueve", "aprieta")
        s.mouse(other, "mueve", "suelta")
        good &= check("un arrastre que sale", s, ["mueve", "aprieta", "mueve", "suelta"])
        s.say(kind="pausa", zona=0, si=True)
        s.mouse(empty, "mueve", *click)
        good &= check("en pausa", s, [])
        s.child.stdin.close()
        s.child.wait(10)
    sys.exit(0 if good else 1)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(Path(sys.argv[1]).resolve())
