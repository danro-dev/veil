# VEIL 0.4 · Windows 11

Dock y panel de escritorio escritos en Rust. Inspirados en [illogical-impulse de end-4](https://ii.clsty.link/en/general/showcase/) y la ampliación gradual de los docks de macOS. Usa Win32, Shell y GDI+ de Windows. No necesita Python, Qt ni WebView.

**Abrir:** doble clic en `Veil.cmd` o en `veil.exe` dentro de la versión portable. Para moverlo a otra carpeta conservando tus preferencias, copiá el ejecutable y `config.toml` juntos.

**Ctrl + Alt + O** abre la vista general en el monitor de la ventana activa, incluso con el dock oculto. Escribí directamente para combinar ventanas, aplicaciones y acciones. «Cambiar a» enfoca una ventana existente y «Abrir» inicia el acceso directo. Si Windows conserva el foco en otra aplicación, hacé clic en la búsqueda antes de escribir.

| Gesto | Resultado |
|---|---|
| Clic en la flor | Ajustes, colores, monitor, tamaño, escala y salida |
| Clic derecho en la flor o clic en Buscar | Vista general |
| Clic en el reloj / clic derecho | Calendario / controles del dock o notificaciones en la barra superior |
| Clic en una aplicación | Abrir, minimizar, enfocar o elegir ventana |
| Clic derecho en una aplicación | Anclados, orden y acciones de ventana o grupo |
| Mayús+clic o clic central | Pedir otra instancia; la aplicación decide si la admite |
| Ctrl+Mayús+clic | Solicitar apertura como administrador con el verbo de Windows `runas` |
| Ctrl+clic | Recorrer ventanas agrupadas |
| Mantener el puntero sobre una aplicación | Miniaturas del grupo. Rueda para paginar, × para solicitar cierre |
| F6 en un panel o la vista general | Abrir menú nativo con nombres de acciones y resultados |
| Arrastrar entre anclados | Reordenar solo en VEIL |
| Rueda sobre el dock | Recorrer iconos cuando no caben |
| Tab / Mayús+Tab | Cambiar entre Todo, Ventanas, Aplicaciones y Acciones |
| Flechas, rueda, Re Pág / Av Pág | Recorrer resultados o páginas de seis miniaturas |
| Enter / Esc | Confirmar / cancelar y volver a la ventana de origen |
| Borrar la consulta | Volver a la selección anterior si sigue disponible |

Para reasignar el atajo, usá **flor → Editar configuración** y cambiá `overview_hotkey = "Ctrl+Alt+O"`. Acepta Ctrl o Alt, Shift opcional y una letra A–Z, un dígito o Space. `""` lo desactiva. Si está ocupado, la cabecera de ajustes indica el conflicto y se mantiene el atajo anterior mientras VEIL siga abierto. `live_previews = false` usa solo iconos. Ambos campos son opcionales en configuraciones 0.2.

## Convivencia con la barra de tareas

**La barra de Windows permanece visible.** El reemplazo está bloqueado hasta cubrir y probar el [inventario de 42 funciones](docs/BARRA-WINDOWS.md). Si tenés una configuración experimental, dejá `replace_taskbar = false`.

- **Flor → Barra superior** habilita Inicio, Buscar, Sistema, idioma, red, sonido, energía, bandeja, calendario y mostrar escritorio. En pantallas estrechas algunos accesos se concentran en Sistema.
- **Sistema** ofrece atajos de Windows, incluidos vista de tareas, escritorios, notificaciones, proyección y accesibilidad. Clic derecho en Inicio, Buscar y Sistema abre el menú avanzado, la búsqueda de Windows y la vista de tareas.
- **Volumen**: rueda ±2 puntos, clic para silenciar, clic derecho para abrir el selector de salida y mezclador. El indicador de red abre los ajustes rápidos.
- **Bandeja** consulta los nombres de controles visibles mediante UI Automation. Clic para invocar, clic derecho para solicitar el menú. Las filas «Menú» solicitan el menú de la aplicación en Explorer. La compatibilidad depende del proveedor. Usá Win+B para acceder directamente a Windows.
- **Mostrar escritorio** está al extremo derecho. Si ocultás el dock al maximizar, acercá el puntero al borde del área útil, justo encima de la barra de Windows.
- Buscá «reservar», «agrupar», «alineación», «segundos», «táctil» o «pantallas» en la vista general para cambiar esos ajustes. Las opciones de reserva y múltiples pantallas son experimentales y se inician apagadas.

En el primer inicio se crea `config.toml` con la plantilla incorporada de `config.example.toml`. Los cambios del panel se guardan en `config.toml` y reemplazan sus comentarios. Es un archivo local excluido de Git: puede contener rutas personales. La barra superior es opcional.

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

`--preview` genera archivos `*.preview.png` de las superficies sin mostrarlas. La vista general usa títulos genéricos y la bandeja se dibuja sin nombres reales. Las capturas incluyen iconos y métricas locales y están excluidas de Git. `--check-overview` es una prueba de desarrollo con VEIL cerrado: abre brevemente la vista, comprueba búsqueda y paneles y cierra sin enviar teclas a otras aplicaciones. Queda la prueba con el atajo físico.

[Especificación actual](docs/SPEC.md) · [Arquitectura](docs/ARCHITECTURE.md) · [Referencias visuales](docs/REFERENCIAS.md) · [72 tareas y pruebas](docs/BACKLOG.md) · [Roadmap](docs/ROADMAP.md)
