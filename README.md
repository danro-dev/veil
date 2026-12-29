# VEIL 0.5 · Windows 11

Dock y panel de escritorio escritos en Rust. Inspirados en [illogical-impulse de end-4](https://ii.clsty.link/en/general/showcase/) y la ampliación gradual de los docks de macOS. Usa Win32, Shell y GDI+ de Windows. No necesita Python, Qt ni WebView.

**Abrir:** doble clic en `Veil.cmd` o en `veil.exe` dentro de la versión portable. Para moverlo a otra carpeta conservando tus preferencias, copiá el ejecutable y `config.toml` juntos.

**Ctrl + Alt + O** abre la vista general en el monitor de la ventana activa, incluso con el dock oculto. Escribí directamente para combinar ventanas, aplicaciones y acciones. «Cambiar a» enfoca una ventana existente y «Abrir» inicia el acceso directo. Si Windows conserva el foco en otra aplicación, hacé clic en la búsqueda antes de escribir.

| Gesto | Resultado |
|---|---|
| Clic en la flor | Ajustes, colores, monitor, tamaño, escala y salida |
| Clic derecho en la flor o clic en Buscar | Vista general |
| Clic en el reloj / clic derecho | Calendario / controles del dock o notificaciones en la barra superior |
| Clic en una aplicación | Abrir, minimizar, enfocar o alternar entre sus ventanas |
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

## Barra superior y recuperación de Windows

La barra superior ocupa los primeros 36 píxeles de borde a borde. Dejá **Reservar espacio** encendido para que las aplicaciones maximizadas queden debajo. El dock inferior se revela al acercar el puntero al borde cuando se activa **Ocultar al maximizar**.

- **Centro**: cada icono corresponde a una ventana. Dejá el puntero encima para ver su título. Clic para activarla. Clic derecho para ver todas. El reloj abre el calendario.
- **Derecha**: red abre el panel Wi-Fi de VEIL. Para redes guardadas se puede solicitar conexión mediante Windows. Las nuevas usan Configuración. Windows puede exigir permiso de ubicación para listar redes. Rueda sobre sonido para cambiar volumen, clic para silenciar y clic derecho para controles. El engranaje abre Ajustes; clic derecho muestra el escritorio.
- **Flor → Ocultar barra Windows** (`replace_taskbar`, apagado en la plantilla portable): mientras VEIL está abierto, un segundo proceso del mismo ejecutable guarda el estado anterior en `veil.taskbar.state`, solicita autoocultamiento y oculta las barras de tareas. Explorer sigue funcionando. La opción también afecta a pantallas secundarias.
- **Recuperación**: `Ctrl + Alt + Mayús + T`, **Restaurar barra** en Ajustes o `Restaurar barra.cmd`. Si ambos procesos terminaron, ejecutá el archivo desde la misma carpeta antes de borrar el estado. Con VEIL activo, la recuperación desactiva la preferencia. Al salir normalmente se restaura la barra y se conserva la preferencia para el siguiente inicio.
- **Bandeja** depende de los controles que expone Explorer. Si están ocultos, el panel ofrece accesos locales y una opción para recuperar los iconos de terceros. [Cobertura y límites](docs/BARRA-WINDOWS.md).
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
