# VEIL · 0.1

Dock flotante para Windows 11 inspirado en [illogical-impulse de end-4](https://ii.clsty.link/en/general/showcase/). Prototipo local en Qt Quick, PySide6 y Win32.

**Inicio:** doble clic en `Veil.cmd`. En una copia nueva requiere [uv](https://docs.astral.sh/uv/) para crear `.venv` con Python 3.12 y descargar las dependencias. Para ver errores desde PowerShell: `.\.venv\Scripts\python.exe main.py`.

- **Flor o reloj:** ajustes de sesión, edición de `config.toml` y salida.
- **Clic izquierdo:** abrir un anclado, enfocar, minimizar o elegir entre varias ventanas.
- **Clic derecho:** menú de ventanas y ajustes. Rueda para desplazarse si hay desbordamiento.
- **Personalización permanente:** editar `config.toml`. Windows admite rutas absolutas con comillas simples en TOML, por ejemplo `pinned = ['C:\Windows\explorer.exe', 'notepad.exe']`. Usar solo ejecutables de confianza. Los cambios válidos del archivo reemplazan los ajustes temporales. Un signo `!` señala errores.

No modifica la barra de tareas, el inicio de sesión ni otros docks. Si hay otra barra superpuesta, aumentar `margin` para subir VEIL.

## Desarrollo

```powershell
uv venv --python 3.12
uv pip install -r requirements.txt
.\.venv\Scripts\python.exe -m unittest -v
.\.venv\Scripts\python.exe smoke.py
```

Las pruebas requieren una sesión gráfica de Windows. `smoke.py` genera `preview.png` local con los iconos del dock. No se incluye en Git.

[Especificación](docs/SPEC.md) · [Diseño y arquitectura](docs/ARCHITECTURE.md) · [Hoja de ruta](docs/ROADMAP.md)
