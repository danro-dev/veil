import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from appearance import CONFIG, palette, read_config, SCHEMES
from windows import groups


class Tests(unittest.TestCase):
    def test_schemes_and_fallback(self):
        for scheme in SCHEMES:
            config = read_config() | {"scheme": scheme}
            dark = palette(config | {"dark": True}, "missing.png")
            self.assertEqual(dark, palette(config | {"dark": True}, ""))
            self.assertNotEqual(dark, palette(config | {"dark": False}, ""))

    def test_invalid(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "test.toml"
            lines = CONFIG.read_text(encoding="utf-8").splitlines()
            for key, value in [("size", "0"), ("gap", "true"), ("scheme", "'unknown'"),
                               ("pinned", "['test.bat']"), ("opacity", "nan")]:
                path.write_text("\n".join(f"{key} = {value}" if line.startswith(key+" ")
                                          else line for line in lines), encoding="utf-8")
                with self.assertRaises(ValueError):
                    read_config(path)

    def test_grouping(self):
        result = groups(["a.exe", "b.exe"], {10: ("A.exe", "a"), 12: ("a.exe", "b"),
                                             13: ("other.exe", "c")})
        self.assertEqual(result["a.exe"]["handles"], [10, 12])
        self.assertFalse(result["other.exe"]["pinned"])
        self.assertFalse(result["b.exe"]["handles"])

    def test_hot_reload(self):
        from main import QApplication, Dock
        app = QApplication.instance() or QApplication([])
        dock = Dock(app)
        old = dock.config
        with patch("main.read_config", side_effect=ValueError("size")):
            dock.reload()
            self.assertTrue(dock.root.property("invalid"))
            self.assertEqual(dock.config, old)
        with patch("main.read_config", return_value=old | {"size": 30}):
            dock.reload()
            app.processEvents()
            self.assertFalse(dock.root.property("invalid"))
            self.assertEqual(dock.root.property("tile"), 46)
        dock.root.hide()

    def test_minimize_restore(self):
        from PySide6.QtWidgets import QApplication, QWidget
        from PySide6.QtTest import QTest
        from windows import focus, gui
        app = QApplication.instance() or QApplication([])
        w = QWidget()
        w.setWindowTitle("VEIL · Prueba de ventana")
        w.show()
        hwnd = int(w.winId())
        try:
            # Background test processes cannot assume Windows grants focus.
            with patch.object(gui, "GetForegroundWindow", return_value=hwnd):
                focus(hwnd, toggle=True)
            QTest.qWait(300)
            self.assertTrue(gui.IsIconic(hwnd))
            focus(hwnd)
            QTest.qWait(300)
            self.assertFalse(gui.IsIconic(hwnd))
        finally:
            w.close()
