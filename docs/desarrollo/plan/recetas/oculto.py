"""Corre una comprobación de VEIL en otro escritorio de Windows: sus ventanas no se ven ni molestan.

    python oculto.py <segundos> [--escenas | --normal] <programa> [argumentos...]

Todo lo que abre queda en un encierro: con prioridad baja, sin poder escribir en el portapapeles,
cambiar parámetros de Windows ni apagar el equipo, y se cierra al terminar. Windows no anida
encierros con esos límites: las pruebas con escenas necesitan --escenas, que los quita. La de la voz
va a tiempo real: con el equipo ocupado necesita --normal, que no le baja la prioridad.
En un escritorio que no se muestra no hay píxeles que leer.
"""
import ctypes as C
import ctypes.wintypes as W
import msvcrt
import os
import subprocess
import sys
import tempfile
import time

user = C.WinDLL("user32", use_last_error=True)
kernel = C.WinDLL("kernel32", use_last_error=True)


class Startup(C.Structure):
    _fields_ = [("cb", W.DWORD), ("r1", W.LPWSTR), ("desktop", W.LPWSTR), ("title", W.LPWSTR)]
    _fields_ += [(n, W.DWORD) for n in ("x", "y", "w", "h", "cw", "ch", "fill", "flags")]
    _fields_ += [("show", W.WORD), ("r2", W.WORD), ("r3", C.c_void_p)]
    _fields_ += [("input", W.HANDLE), ("output", W.HANDLE), ("error", W.HANDLE)]


class Process(C.Structure):
    _fields_ = [("process", W.HANDLE), ("thread", W.HANDLE), ("pid", W.DWORD), ("tid", W.DWORD)]


class Limits(C.Structure):
    _fields_ = [("t1", C.c_int64), ("t2", C.c_int64), ("flags", W.DWORD)]
    _fields_ += [("low", C.c_size_t), ("high", C.c_size_t), ("count", W.DWORD)]
    _fields_ += [("affinity", C.c_size_t), ("priority", W.DWORD), ("scheduling", W.DWORD)]
    _fields_ += [("io", C.c_uint64 * 6), ("memory", C.c_size_t * 4)]


user.CreateDesktopW.restype = W.HANDLE
user.CreateDesktopW.argtypes = [W.LPCWSTR, C.c_void_p, C.c_void_p, W.DWORD, W.DWORD, C.c_void_p]
kernel.CreateJobObjectW.restype = W.HANDLE
kernel.SetInformationJobObject.argtypes = [W.HANDLE, C.c_int, C.c_void_p, W.DWORD]
kernel.AssignProcessToJobObject.argtypes = [W.HANDLE, W.HANDLE]
kernel.WaitForSingleObject.argtypes = [W.HANDLE, W.DWORD]
kernel.TerminateJobObject.argtypes = [W.HANDLE, W.UINT]
kernel.ResumeThread.argtypes = [W.HANDLE]
kernel.GetExitCodeProcess.argtypes = [W.HANDLE, C.POINTER(W.DWORD)]


def main():
    seconds, args = float(sys.argv[1]), sys.argv[2:]
    scenes, normal = args[0] == "--escenas", args[0] == "--normal"
    command = subprocess.list2cmdline(args[scenes or normal:])
    priority = 0x20 if normal else 0x4000
    name = f"VeilPrueba{os.getpid()}"
    if not user.CreateDesktopW(name, None, None, 0, 0x10000000, None):
        sys.exit(f"Windows no creó el escritorio: {C.get_last_error()}")
    job, limits = kernel.CreateJobObjectW(None, None), Limits()
    limits.flags, limits.priority = 0x2000 | 0x20, priority  # se cierra todo junto
    assert kernel.SetInformationJobObject(job, 9, C.byref(limits), C.sizeof(limits))
    if not scenes:
        assert kernel.SetInformationJobObject(job, 4, C.byref(W.DWORD(0x80 | 0x10 | 0x8 | 0x4)), 4)
    out = tempfile.TemporaryFile()
    handle = msvcrt.get_osfhandle(out.fileno())
    os.set_handle_inheritable(handle, True)
    start = Startup(cb=C.sizeof(Startup), desktop="winsta0\\" + name, flags=0x100)
    start.output = start.error = handle
    p = Process()
    flags = 0x4 | priority | 0x08000000  # detenido y sin consola
    line = C.create_unicode_buffer(command)
    if not kernel.CreateProcessW(None, line, None, None, True, flags, None, None, C.byref(start), C.byref(p)):
        sys.exit(f"No arrancó: {C.get_last_error()}")
    if not kernel.AssignProcessToJobObject(job, p.process):
        kernel.TerminateProcess(W.HANDLE(p.process), 1)
        sys.exit("Windows no dejó encerrarlo")
    kernel.ResumeThread(p.thread)
    end, code = time.time() + seconds, W.DWORD()
    done = False
    while not done and time.time() < end:
        done = kernel.WaitForSingleObject(p.process, 250) == 0
    kernel.GetExitCodeProcess(p.process, C.byref(code))
    kernel.TerminateJobObject(job, 1)
    out.seek(0)
    sys.stdout.reconfigure(encoding="utf8")
    print(out.read().decode("utf8", "replace"))
    print(f"Terminó con código {code.value}" if done else "Cortado por tiempo")
    sys.exit(code.value if done else 1)


main()
