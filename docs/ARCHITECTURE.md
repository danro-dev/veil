# Arquitectura nativa

## Decisión 002 · Rust y Win32

Se reemplazó el prototipo PySide6/QML de `dc1eae1`. Rust controla las ventanas, el renderizado y la interacción. La elección prioriza el requisito de una sola implementación en Rust y el acceso a la Shell. No hay una comparativa de Tauri, Qt y Win32 en condiciones equivalentes.

La [separación del dock de end-4](https://github.com/end-4/dots-hyprland/tree/main/dots/.config/quickshell/ii/modules/ii/dock) inspiró la división de presentación y comportamiento. La paleta es propia; no implementa el algoritmo HCT de Material Color Utilities.

| Módulo | Responsabilidad |
|---|---|
| `main.rs` | Bucle de Windows, exclusión por mutex, disposición por monitor, temporizadores, entradas y cambios de configuración |
| `shell.rs` | Lectura de Taskband y accesos directos, COM, iconos, AUMID, enumeración y activación |
| `draw.rs` | DIB BGRA premultiplicado, GDI+, ventanas por capas, caché de imágenes y exportación PNG |
| `theme.rs` | Validación TOML, persistencia por reemplazo y colores |
| `dock.rs` | Geometría, curva de ampliación, pruebas de puntero y dibujo |
| `panel.rs` | Panel de ajustes, accesos, indicadores, barra y acciones compartidas |
| `hotkey.rs` | Registro del atajo con Win32, detección de conflictos y liberación |
| `search.rs` | Catálogo, categorías, filtrado y selección por identidad |
| `overview.rs` | Ventana de nivel superior, composición DWM, geometría de tarjetas y navegación |
| `check.rs` | Prueba de integración interactiva en compilaciones de desarrollo |
| `system.rs` | Core Audio, conectividad WinRT, distribución de teclado, energía, calendario y atajos explícitos |
| `tray.rs` | Lectura UI Automation en un hilo COM MTA. La selección incluye versión, posición y comprobación del nombre original. |
| `peek.rs` | Grupo DWM sin cambio de foco, tolerancia al cruce del puntero y liberación al cerrar |
| `drag.rs` | IDropTarget de OLE para activar ventanas; rechaza cualquier transferencia de datos |
| `appbar.rs` | Registro opcional de VEIL con ABM_NEW, negociación de área, ABM_REMOVE al liberar y barras secundarias |
| `bar.rs` | Dibujo de barra, zonas de clic y selección por identidad de ventana |
| `monitor.rs` | Hilo COM con canales acotados para el estado de audio, energía, conectividad y ventanas |
| `wifi.rs` | Redes visibles y solicitud de conexión con un perfil guardado, mediante Native Wi-Fi |
| `taskbar.rs` | Auxiliar de ocultamiento, vigilancia del proceso principal, copia del estado y restauración |

## Decisión 005 · Separar área de trabajo e interfaz

La reserva superior es independiente del ocultamiento inferior. Si se pide reserva, la barra principal espera a que el área útil empiece debajo de ella. Un temporizador de 65 ms comprueba foco y bordes y consume resultados disponibles. La enumeración periódica de procesos y dispositivos se ejecuta en otro hilo. El panel de Internet consulta WLAN bajo demanda y evita Win+A. El auxiliar de barra nativa se inicia exclusivamente en uso normal con `replace_taskbar = true`; las vistas previas y las pruebas de desarrollo lo omiten.

## Decisión 004 · Mantener Explorer

La versión 0.4 conserva la barra de tareas y no incluye código de ocultamiento. La integración de bandeja consulta controles que Windows expone en `Shell_TrayWnd` mientras el panel está abierto. Los nombres permanecen en memoria y se actualizan cada cuatro segundos. Las referencias COM viven en el mismo hilo que las obtuvo. Un cambio de lista invalida la selección. Se usa `Invoke` o `ShowContextMenu` cuando el proveedor lo admite. La barra superior puede reservar espacio propio. La pantalla y los controles de otras aplicaciones siguen bajo su gestión original.

## Decisión 003 · Vista general

Se usa una ventana normal de nivel superior y `BitBlt` para el fondo de la vista general. DWM compone las miniaturas sobre ella. El dock y los paneles existentes siguen usando ventanas por capas. Los registros DWM se liberan al filtrar, cambiar de página o cerrar; la vista guarda como máximo seis. Un registro aceptado por DWM no garantiza que una aplicación protegida muestre contenido.

El estado de ventana conserva HWND, proceso e hilo. El monitor y el título pueden cambiar sin alterar la identidad. La selección guarda la acción de destino; si desaparece, Enter queda deshabilitado hasta elegir otro resultado. Antes de enfocar se comprueban de nuevo el PID y el hilo. El catálogo de accesos del menú Inicio se lee en un hilo independiente al arrancar.

## Integraciones delicadas

- `Explorer\Taskband\Favorites` se consulta en modo lectura. Su formato es privado y puede variar. Se verifican longitudes y se cotejan textos UTF-16 con archivos conocidos de `TaskBar`, `ImplicitAppShortcuts` e identificadores resolubles en `shell:AppsFolder`. Si cambia el formato pueden faltar apps empaquetadas y el orden. No se escribe en el registro.
- El clic conserva el `.lnk` original, incluidos sus argumentos. Se agrupa por ruta de ejecutable o AUMID. Perfiles y aplicaciones web alojados en un mismo ejecutable pueden compartir ventana. Se omiten ventanas inaccesibles, ocultas y auxiliares.
- La superficie se actualiza con `UpdateLayeredWindow`. La ampliación usa una curva de coseno centrada en el cursor, interpolación exponencial y una base fija. Se repinta mientras converge la escala. El escritorio se consulta cada 500 ms y la configuración, fondo y anclados cada dos segundos.
- La imagen estática anunciada por Windows se muestrea por regiones de color. Se filtran tonos casi neutros y se ajusta la saturación del acento. Un video de LiveWall puede exponer una sola imagen fija. Las superficies translúcidas no aplican desenfoque del fondo.
- El panel dibuja sus propios controles. Todavía no hay proveedor UI Automation para lectores de pantalla. La extracción de iconos y el muestreo se hacen en el hilo de interfaz; si el sistema tarda puede haber pausas.
