# VEIL 0.2 · Windows 11

Dock y panel de escritorio escritos en Rust. Inspirados en [illogical-impulse de end-4](https://ii.clsty.link/en/general/showcase/) y la ampliación gradual de los docks de macOS. Usa Win32, Shell y GDI+ de Windows. No necesita Python, Qt ni WebView.

**Abrir:** doble clic en `Veil.cmd`. Si ya está compilado, también podés abrir `target\release\veil.exe`. Para moverlo a otra carpeta copiá el ejecutable y `config.toml` juntos.

| Gesto | Resultado |
|---|---|
| Clic en la flor | Ajustes, colores, monitor, tamaño, escala y salida |
| Clic derecho en la flor | Buscador de aplicaciones |
| Clic en el reloj | Controles, audio y accesos a ajustes de Windows |
| Clic en una aplicación | Abrir, minimizar, enfocar o elegir ventana |
| Clic derecho en una aplicación | Abrir, anclar, quitar o restaurar el orden de Windows |
| Arrastrar entre anclados | Reordenar solo en VEIL |
| Rueda sobre el dock | Recorrer iconos cuando no caben |
| Escribir en Aplicaciones o Ventanas | Filtrar; ↑ ↓ y Enter para abrir, Esc para cerrar |

En el primer inicio se crea `config.toml` con la plantilla incorporada de `config.example.toml`. Los cambios del panel se guardan en `config.toml` y reemplazan sus comentarios. Es un archivo local excluido de Git: puede contener rutas personales. Al activar el autoocultamiento, acercá el cursor a los últimos seis píxeles del área de trabajo, justo encima de la barra de tareas. La barra superior es opcional. VEIL no modifica la configuración de Explorer ni registra inicio automático.

## Compilación

Rust estable x64 MSVC, Visual Studio Build Tools con C++ y Windows SDK. En una consola de desarrollo:

```powershell
.\build.cmd build --release --locked
.\build.cmd test --locked
.\build.cmd clippy --locked -- -D warnings
.\build.cmd run --locked -- --preview
```

Si están instaladas las herramientas MSVC pero faltan las bibliotecas del SDK, esta copia admite las del paquete oficial [Microsoft.Windows.SDK.CPP.x64](https://www.nuget.org/packages/Microsoft.Windows.SDK.CPP.x64/10.0.26100.9457) extraído bajo `target\sdk`. Esa carpeta es local y `cargo clean` la borra. Para recompilar el ejecutable de producción, primero cerrar VEIL desde la flor.

`--preview` genera `rust.preview.png` y `panel.preview.png` sin mostrar las ventanas. Las capturas incluyen iconos locales y están excluidas de Git.

[Especificación actual](docs/SPEC.md) · [Arquitectura](docs/ARCHITECTURE.md) · [Referencias visuales](docs/REFERENCIAS.md) · [72 tareas y pruebas](docs/BACKLOG.md) · [Roadmap](docs/ROADMAP.md)
