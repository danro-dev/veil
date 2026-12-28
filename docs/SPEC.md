# VEIL · Especificación v0.1

Objetivo: abrir y recuperar aplicaciones desde una sola superficie compacta que armonice con el fondo de Windows 11. Referencia principal: [illogical-impulse, edición Quickshell](https://ii.clsty.link/en/general/showcase/). El dock debe poder convivir con RustyFiles y Explorer sin cambiar la configuración del sistema.

## Contrato de la primera versión

| ID | Comportamiento | Verificación |
|---|---|---|
| D01 | Una instancia por carpeta temporal de usuario. Dock centrado sobre el área útil del monitor principal. | Ejecutar `Veil.cmd` dos veces. Verificar centro con `smoke.py`. |
| D02 | Los anclados aparecen primero; las demás ventanas visibles conservan su orden relativo al cambiar el foco. | Abrir dos ventanas del mismo ejecutable y alternar. Comprobar un solo icono con menú. |
| D03 | Un clic abre una aplicación anclada inactiva. Si hay una sola ventana la recupera o minimiza. | Probar Bloc de notas. Si Windows deniega foco se solicita atención en la barra. |
| D04 | Al cambiar el fondo estático o su fecha de modificación se calcula una paleta Material. | Alternar fondo claro y oscuro. Si no se puede leer la imagen, verificar que se usa `seed`. |
| D05 | El TOML se vuelve a leer cada 2 s. Un error durante la edición conserva la última configuración válida. | Guardar `size = 0`, revisar el indicador y restaurar un valor válido. Al iniciar con configuración inválida se informa el error y se sale. |
| D06 | Cierre accesible desde la flor y el reloj. Sin registro de arranque, privilegios elevados ni cambios al shell. | Cerrar VEIL y comprobar que la barra de Windows sigue operativa. |
| D07 | Si la ventana activa ocupa exactamente el monitor principal se oculta el dock. | Probar F11 y retorno al escritorio. Pendiente comprobar juegos y pantallas con DPI mixto. |

## Diseño

La superficie base usa `surface_container`. El botón de ajustes usa `primary/on_primary`, el reloj usa `secondary_container/on_secondary_container`. El círculo del botón cambia de radio y rota la flor al pasar el puntero. Elevación del icono: 3 px; escala: 1,12; duración: 180 ms. Con `motion = false` los cambios son instantáneos.

Indicadores: punto de 4 px para ventana abierta, trazo de 10 px para varias ventanas, cápsula de 19 px para la activa. Los iconos conservan sus colores para identificar las aplicaciones. La rueda desplaza la lista al exceder el área disponible.

## Parámetros

Edición permanente en `config.toml`. Tamaños en píxeles lógicos. `size` 22–64, `gap` 0–24, `margin` 0–120, `radius` 0–64, `opacity` 0,45–1. `motion`, `clock`, `dark` y `wallpaper` son booleanos. `scheme` admite `expressive`, `vibrant`, `tonalspot`, `monochrome`. `seed` es un color `#RRGGBB`. `pinned` es una lista de ejecutables, sin argumentos. Todos los campos son obligatorios.

Los cambios rápidos del menú se descartan al salir o cambiar los valores del archivo. Ningún tema descargado debe poder introducir comandos o anclados sin revisión.

## Límites conocidos

- Agrupación por nombre de ejecutable: dos rutas con el mismo nombre comparten botón. Algunas aplicaciones empaquetadas pueden compartir icono o proceso anfitrión. Ventanas protegidas pueden faltar.
- El dock ocupa espacio sobre ventanas maximizadas. En v0.1 no reserva espacio ni oculta otras barras.
- Windows puede informar una imagen fija al usar fondos animados. La extracción de colores ocurre en el hilo de la interfaz y puede causar una pausa al cambiar el fondo.
- Sin instalador, control por teclado completo, gestión de escritorios ni persistencia de los ajustes rápidos.
