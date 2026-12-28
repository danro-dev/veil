# Arquitectura y decisiones

## Referencia de end-4

En [Appearance.qml](https://github.com/end-4/dots-hyprland/blob/main/dots/.config/quickshell/ii/modules/common/Appearance.qml) se centralizan colores, curvas y formas. En [dock](https://github.com/end-4/dots-hyprland/tree/main/dots/.config/quickshell/ii/modules/ii/dock) se separan visibilidad, lista, previsualizaciones y botones. VEIL toma esas decisiones de organización como inspiración. El código y la flor de VEIL son propios. Quickshell depende del escritorio Linux; las operaciones de ventana aquí se resuelven con Win32.

## Decisión 001 · prototipo Qt Quick

Python 3.12 aislado con uv y PySide6 permite validar QML sin compilar C++ o CXX-Qt. El coste incluye el intérprete, Qt, Pillow y NumPy. Mantener la frontera con Windows en un módulo permite comparar Rust o una implementación nativa si las mediciones lo justifican. Antes de distribuir, revisar licencias de todas las dependencias, módulos Qt y condiciones de redistribución.

```mermaid
flowchart LR
  Win32 --> windows.py --> main.py
  TOML --> appearance.py
  Wallpaper --> appearance.py --> main.py
  main.py --> Dock.qml --> DockButton.qml
  DockButton.qml -->|acción| main.py
  main.py -->|enfoque| windows.py
```

- `main.py`: ciclo de vida, exclusión mediante QLockFile, snapshots de ventanas cada 600 ms, recarga de preferencias y menú de sesión. El modelo cambia al variar las aplicaciones o cantidades. El foco tiene su propia propiedad.
- `windows.py`: filtra ventanas ocultas, auxiliares y cloaked. Lee iconos con WM_GETICON con límite de espera y alternativa del sistema. Resuelve las rutas ancladas una vez por sesión con caché acotada.
- `appearance.py`: valida la configuración; lee el fondo con SPI_GETDESKWALLPAPER, reduce la imagen y genera tonos con Material Color Utilities. El procesamiento es local.
- `Dock.qml` y `DockButton.qml`: ventana sin foco, lista desplazable, reloj y animaciones. Los comandos pasan por el puente de Qt. No se ejecutan cadenas de shell desde QML.

## Validación

Muestra inicial local del 28/12/2026: en 15 segundos, 129 MiB RSS y 1,0 % de un núcleo según psutil (12 procesadores lógicos). Supera el objetivo de memoria. Es una muestra breve, pendiente repetir con el protocolo de 0.2.

`test_veil.py` verifica agrupación, configuraciones inválidas, paletas, recarga y minimizar/restaurar una ventana de prueba. La condición de primer plano se simula en la prueba de minimización. `smoke.py` usa el renderizador real. Para medir, registrar RSS y CPU del proceso del dock tras estabilizar, número de ventanas, DPI y duración; separar CPU por núcleo de CPU global. Repetir con cambios de foco y de wallpaper.
