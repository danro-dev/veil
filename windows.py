import ctypes
import os
import shutil
from functools import lru_cache
from pathlib import Path

import pywintypes
import win32api
import win32con as c
import win32gui as gui
import win32process
from PySide6.QtCore import QFileInfo, QSize
from PySide6.QtGui import QImage
from PySide6.QtQuick import QQuickImageProvider
from PySide6.QtWidgets import QFileIconProvider

SKIP = {"Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd",
        "Windows.UI.Core.CoreWindow", "tooltips_class32"}


def windows():
    result = {}

    def collect(hwnd, _):
        try:
            if not gui.IsWindowVisible(hwnd) or gui.GetClassName(hwnd) in SKIP:
                return
            style = gui.GetWindowLong(hwnd, c.GWL_EXSTYLE)
            if style & c.WS_EX_TOOLWINDOW or (gui.GetWindow(hwnd, c.GW_OWNER)
                                             and not style & c.WS_EX_APPWINDOW):
                return
            title = gui.GetWindowText(hwnd)
            if not title:
                return
            cloaked = ctypes.c_int()
            ctypes.windll.dwmapi.DwmGetWindowAttribute(
                ctypes.c_void_p(hwnd), 14, ctypes.byref(cloaked), 4)
            pid = win32process.GetWindowThreadProcessId(hwnd)[1]
            if cloaked.value or pid == os.getpid():
                return
            with_process = win32api.OpenProcess(0x1000, False, pid)
            try:
                path = win32process.GetModuleFileNameEx(with_process, 0)
            finally:
                with_process.Close()
            if Path(path).name.lower() not in ("shellexperiencehost.exe", "searchhost.exe",
                                                "startmenuexperiencehost.exe", "textinputhost.exe"):
                result[hwnd] = (path, title)
        except pywintypes.error:
            pass  # The window may close during enumeration or deny access.

    gui.EnumWindows(collect, None)
    return result


@lru_cache(maxsize=128)
def resolve(command):
    return shutil.which(command) or command


def groups(pins, entries):
    apps = {}
    for command in pins:
        path = resolve(command)
        key = Path(path).name.casefold()
        apps[key] = dict(path=path, handles=[], pinned=True)
    for hwnd, (path, _) in entries.items():
        key = Path(path).name.casefold()
        app = apps.setdefault(key, dict(path=path, handles=[], pinned=False))
        app["handles"].append(hwnd)
    return apps


def focus(hwnd, toggle=False):
    if toggle and gui.GetForegroundWindow() == hwnd:
        ctypes.windll.user32.ShowWindowAsync(ctypes.c_void_p(hwnd), c.SW_MINIMIZE)
        return
    if gui.IsIconic(hwnd):
        gui.ShowWindow(hwnd, c.SW_RESTORE)
    if not ctypes.windll.user32.SetForegroundWindow(ctypes.c_void_p(hwnd)):
        # Foreground lock: request attention without simulating user input.
        gui.FlashWindowEx(hwnd, c.FLASHW_TRAY, 2, 0)


def fullscreen(hwnd):
    try:
        if not hwnd or gui.GetClassName(hwnd) in SKIP or gui.IsIconic(hwnd):
            return False
        monitor = win32api.GetMonitorInfo(win32api.MonitorFromWindow(hwnd, 2))["Monitor"]
        return monitor[:2] == (0, 0) and gui.GetWindowRect(hwnd) == monitor
    except pywintypes.error:
        return False


class Icons(QQuickImageProvider):
    def __init__(self):
        super().__init__(QQuickImageProvider.Image)
        self.images = {}
        self.files = QFileIconProvider()

    def register(self, key, app):
        token = key.encode().hex() + str(int(bool(app["handles"])))
        if token in self.images:
            return token
        image = QImage()
        if app["handles"]:
            try:
                _, icon = gui.SendMessageTimeout(app["handles"][0], c.WM_GETICON,
                                                 c.ICON_BIG, 0, c.SMTO_ABORTIFHUNG, 40)
                if icon:
                    image = QImage.fromHICON(icon)
            except (pywintypes.error, OverflowError):
                pass
        if image.isNull():
            icon = self.files.icon(QFileInfo(app["path"]))
            if icon.isNull():
                icon = self.files.icon(QFileIconProvider.File)
            image = icon.pixmap(QSize(64, 64)).toImage()
        self.images[token] = image
        return token

    def requestImage(self, key, size, requestedSize):
        image = self.images.get(key, QImage())
        size.setWidth(image.width())
        size.setHeight(image.height())
        return image
