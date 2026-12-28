# VEIL 0.3 · Windows 11

Dock y panel de escritorio escritos en Rust. Inspirados en [illogical-impulse de end-4](https://ii.clsty.link/en/general/showcase/) y la ampliación gradual de los docks de macOS. Usa Win32, Shell y GDI+ de Windows. No necesita Python, Qt ni WebView.

**Abrir:** doble clic en `Veil.cmd` o en `veil.exe` dentro de la versión portable. Para moverlo a otra carpeta conservando tus preferencias, copiá el ejecutable y `config.toml` juntos.

**Ctrl + Alt + O** abre la vista general en el monitor de la ventana activa, incluso con el dock oculto. Escribí directamente para combinar ventanas, aplicaciones y acciones. «Cambiar a» enfoca una ventana existente y «Abrir» inicia el acceso directo. Si Windows conserva el foco en otra aplicación, hacé clic en la búsqueda antes de escribir.

| Gesto | Resultado |
|---|---|
| Clic en la flor | Ajustes, colores, monitor, tamaño, escala y salida |
| Clic derecho en la flor o lado izquierdo de la barra | Vista general |
| Clic en el reloj | Controles, audio y accesos a ajustes de Windows |
| Clic en una aplicación | Abrir, minimizar, enfocar o elegir ventana |
| Clic derecho en una aplicación | Abrir, anclar, quitar o restaurar el orden de Windows |
| Arrastrar entre anclados | Reordenar solo en VEIL |
| Rueda sobre el dock | Recorrer iconos cuando no caben |
| Tab / Mayús+Tab | Cambiar entre Todo, Ventanas, Aplicaciones y Acciones |
| Flechas, rueda, Re Pág / Av Pág | Recorrer resultados o páginas de seis miniaturas |
| Enter / Esc | Confirmar / cancelar y volver a la ventana de origen |
| Borrar la consulta | Volver a la selección anterior si sigue disponible |

Para reasignar el atajo, usá **flor → Editar configuración** y cambiá `overview_hotkey = "Ctrl+Alt+O"`. Acepta Ctrl o Alt, Shift opcional y una letra A–Z, un dígito o Space. `""` lo desactiva. Si está ocupado, la cabecera de ajustes indica el conflicto y se mantiene el atajo anterior mientras VEIL siga abierto. `live_previews = false` usa solo iconos. Ambos campos son opcionales en configuraciones 0.2.

En el primer inicio se crea `config.toml` con la plantilla incorporada de `config.example.toml`. Los cambios del panel se guardan en `config.toml` y reemplazan sus comentarios. Es un archivo local excluido de Git: puede contener rutas personales. Al activar el autoocultamiento, acercá el cursor a los últimos seis píxeles del área de trabajo, justo encima de la barra de tareas. La barra superior es opcional. VEIL no modifica la configuración de Explorer ni registra inicio automático.

## Compilación

Rust estable x64 MSVC, Visual Studio Build Tools con C++ y Windows SDK. En una consola de desarrollo:

```powershell
.\build.cmd build --release --locked
.\build.cmd test --locked
.\build.cmd clippy --locked -- -D warnings
.\build.cmd run --locked -- --preview
.\build.cmd run --locked -- --check-overview
```

Si están instaladas las herramientas MSVC pero faltan las bibliotecas del SDK, esta copia admite las del paquete oficial [Microsoft.Windows.SDK.CPP.x64](https://www.nuget.org/packages/Microsoft.Windows.SDK.CPP.x64/10.0.26100.9457) extraído bajo `target\sdk`. Esa carpeta es local y `cargo clean` la borra. Para recompilar el ejecutable de producción, primero cerrar VEIL desde la flor.

`--preview` genera `rust.preview.png`, `panel.preview.png` y `overview.preview.png` sin mostrar las ventanas. En la última se sustituyen títulos y miniaturas por etiquetas genéricas e iconos. Las capturas incluyen iconos locales y están excluidas de Git. `--check-overview` es una prueba de desarrollo con VEIL cerrado: abre brevemente la vista, comprueba la búsqueda y cierra sin enviar teclas a otras aplicaciones. No sustituye la prueba con el atajo físico.

[Especificación actual](docs/SPEC.md) · [Arquitectura](docs/ARCHITECTURE.md) · [Referencias visuales](docs/REFERENCIAS.md) · [72 tareas y pruebas](docs/BACKLOG.md) · [Roadmap](docs/ROADMAP.md)
