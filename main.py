import os
import sys
from pathlib import Path

import pywintypes
import win32gui
from PySide6.QtCore import QObject, QTimer, Slot, QDateTime, QLockFile, QStandardPaths
from PySide6.QtGui import QCursor
from PySide6.QtQml import QQmlApplicationEngine
from PySide6.QtWidgets import QApplication, QMenu, QMessageBox, QToolTip

from appearance import CONFIG, palette, read_config, wallpaper
from windows import Icons, windows, groups, fullscreen, focus


class Dock(QObject):
    def __init__(self, app):
        super().__init__()
        self.screen = app.primaryScreen()
        self.icons = Icons()
        self.engine = QQmlApplicationEngine()
        self.engine.addImageProvider("apps", self.icons)
        self.saved = self.config = read_config()
        self.wall = wallpaper()
        self.colors = palette(self.config, self.wall[0])
        self.engine.setInitialProperties(dict(bridge=self, settings=self.config,
                                              tones=self.colors, area=self.screen.availableGeometry()))
        self.engine.load(str(Path(__file__).with_name("Dock.qml")))
        if not self.engine.rootObjects():
            raise RuntimeError("No se pudo cargar Dock.qml")
        self.root = self.engine.rootObjects()[0]
        self.screen.availableGeometryChanged.connect(lambda rect: self.root.setProperty("area", rect))
        self.rows = []
        self.order = []
        self.error = ""
        self.minute = None
        self.refresh()
        self.timers = []
        for interval, callback in [(600, self.refresh), (2000, self.reload)]:
            timer = QTimer(self)
            timer.timeout.connect(callback)
            timer.start(interval)
            self.timers.append(timer)

    def reload(self):
        try:
            config = read_config()
            wall = wallpaper()
            if config != self.saved or wall != self.wall:
                self.apply(config if config != self.saved else self.config, wall)
                self.saved = config
            self.error = ""
        except (ValueError, OSError, TypeError, KeyError) as exc:
            self.error = str(exc)
        self.root.setProperty("invalid", bool(self.error))

    def apply(self, config, wall):
        colors = palette(config, wall[0])
        self.config, self.wall, self.colors = config, wall, colors
        self.root.setProperty("settings", config)
        self.root.setProperty("tones", colors)
        self.refresh()

    def refresh(self):
        active = win32gui.GetForegroundWindow()
        visible = not fullscreen(active)
        if visible != self.root.isVisible():
            self.root.setVisible(visible)
        now = QDateTime.currentDateTime()
        if self.minute != now.toSecsSinceEpoch() // 60:
            self.minute = now.toSecsSinceEpoch() // 60
            self.root.setProperty("now", now)
        self.entries = windows()
        self.apps = groups(self.config["pinned"], self.entries)
        pins = [k for k, v in self.apps.items() if v["pinned"]]
        order = pins + [k for k in self.order if k in self.apps and k not in pins]
        self.order = order + [k for k in self.apps if k not in order]
        rows = []
        selected = ""
        for key in self.order:
            item = self.apps[key]
            if active in item["handles"]:
                selected = key
            rows.append(dict(key=key, icon=self.icons.register(key, item),
                             count=len(item["handles"]), name=Path(item["path"]).stem))
        if rows != self.rows:
            self.root.setProperty("items", rows)
            self.rows = rows
        if self.root.property("activeKey") != selected:
            self.root.setProperty("activeKey", selected)

    @Slot(str)
    def hint(self, text):
        if text:
            QToolTip.showText(QCursor.pos(), text)
        else:
            QToolTip.hideText()

    def perform(self, action):
        try:
            action()
        except (OSError, pywintypes.error) as exc:
            self.hint(f"Windows: {exc}")
        QTimer.singleShot(120, self.refresh)

    @Slot(str, bool)
    def activate(self, key, menu):
        item = self.apps.get(key)
        if not item:
            return
        handles = item["handles"]
        if menu or len(handles) > 1:
            popup = self.menu()
            actions = {}
            for hwnd in handles:
                title = self.entries[hwnd][1][:64].replace("&", "&&")
                actions[popup.addAction(title)] = lambda h=hwnd: focus(h)
            if handles:
                popup.addSeparator()
            if item["pinned"]:
                actions[popup.addAction("Abrir otra instancia")] = lambda: os.startfile(item["path"])
            actions[popup.addAction("Ajustes de VEIL")] = self.options
            chosen = popup.exec(QCursor.pos())
            if chosen in actions:
                self.perform(actions[chosen])
        elif handles:
            self.perform(lambda: focus(handles[0], True))
        else:
            self.perform(lambda: os.startfile(item["path"]))

    def menu(self):
        popup = QMenu()
        t = self.colors
        popup.setStyleSheet(f"""
          QMenu {{background:{t['surface_container']};color:{t['on_surface']};
                  padding:6px;border:1px solid {t['outline_variant']};}}
          QMenu::item {{padding:8px 20px;border-radius:10px;}}
          QMenu::item:selected {{background:{t['secondary_container']};color:{t['on_secondary_container']};}}
        """)
        return popup

    @Slot()
    def options(self):
        popup = self.menu()
        popup.addAction("VEIL   /   Esta sesión").setEnabled(False)
        choices = {}
        for key, label in [("dark", "Modo oscuro"), ("wallpaper", "Colores del fondo"),
                           ("motion", "Animaciones"), ("clock", "Reloj")]:
            action = popup.addAction(label)
            action.setCheckable(True)
            action.setChecked(self.config[key])
            choices[action] = {key: not self.config[key]}
        for name, values in [("Compacto", (28, 2, 20)), ("Clásico", (36, 4, 32)),
                             ("Amplio", (46, 8, 38))]:
            choices[popup.addAction(name)] = dict(zip(("size", "gap", "radius"), values))
        popup.addSeparator()
        if self.error:
            popup.addAction("Revisá config.toml: " + self.error[:60]).setEnabled(False)
        edit = popup.addAction("Editar config.toml")
        close = popup.addAction("Salir de VEIL")
        selected = popup.exec(QCursor.pos())
        if selected in choices:
            self.apply(self.config | choices[selected], self.wall)
        elif selected == edit:
            import subprocess
            subprocess.Popen(["notepad.exe", str(CONFIG)])
        elif selected == close:
            QApplication.quit()


if __name__ == "__main__":
    app = QApplication(sys.argv)
    app.setQuitOnLastWindowClosed(False)
    lock = QLockFile(QStandardPaths.writableLocation(QStandardPaths.TempLocation) + "/veil-dock.lock")
    if not lock.tryLock(0):
        sys.exit("VEIL ya está activo")
    try:
        dock = Dock(app)
    except Exception as exc:
        if sys.stdout is None:
            QMessageBox.critical(None, "VEIL", str(exc))
        raise
    sys.exit(app.exec())
