# VEIL 0.5 · Contrato de uso

**Condición de uso:** ocultamiento de la barra nativa opcional y reversible. [Funciones y pruebas de aceptación](BARRA-WINDOWS.md).

## Componentes

1. **Dock.** Una instancia por sesión. Centrado por defecto en el monitor elegido. Ocultar en pantalla completa si la ventana activa detectada coincide con los límites del monitor. El autoocultamiento al maximizar es opcional.
2. **Anclados.** Leer los accesos de Windows en orden, aplicar las preferencias locales y sumar las aplicaciones abiertas. Al pasar el puntero se muestra el nombre. Un punto significa una ventana, una línea corta varias y la línea de acento marca la activa.
3. **Ajustes.** Cristal, Material y Minimal; paleta clara u oscura, color del fondo o cinco acentos manuales. Los cambios se guardan al pulsar el control. Ante un error durante la edición conservar los últimos valores válidos y marcar la flor. Si hay un error al iniciar, informar y salir.
4. **Búsqueda unificada.** Combinar ventanas, anclados, accesos directos de Inicio y acciones. Escribir filtra por palabras sin distinguir mayúsculas y acentos vocálicos. Tab cambia la categoría. Si desaparece la selección, exigir otra selección explícita para confirmar.
5. **Vista general.** Ctrl+Alt+O, clic derecho en la flor o barra. Seis tarjetas por página, agrupadas por pantalla tras la ventana de origen. DWM cuando se admite, iconos para minimizadas o sin miniatura. Esc intenta restaurar la ventana anterior. Si Windows deniega el foco inicial, se ofrece activar la vista con un clic durante seis segundos. La cuadrícula no reproduce la geometría del escritorio ni cambia de espacio virtual.
6. **Controles y accesos.** Energía, teclas multimedia, Wi-Fi, Bluetooth, pantalla, sonido, notificaciones y accesos locales. VEIL enumera redes al abrir o actualizar el panel. Windows administra las claves y la configuración avanzada.
7. **Barra superior.** De borde a borde, 36 píxeles reservados por defecto. Inicio, Buscar, Sistema, aplicación activa, multimedia, ventanas, reloj, idioma, conectividad, volumen, energía, bandeja y ajustes. Los paneles de la barra se abren debajo del control en su monitor. El centro muestra hasta nueve ventanas; la vista general permite encontrar las demás.
8. **Grupos.** Miniaturas tras 460 ms, hasta cuatro por página. Clic activa; × solicita cierre mediante WM_CLOSE. Cierre colectivo con confirmación. En arrastre OLE, solicitar foco tras mantener el elemento sobre una app abierta, sin aceptar ni leer el contenido.
9. **Paneles.** Tab, Mayús+Tab, flechas, Enter, Espacio y Esc. F6 abre un menú nativo. Calendario mensual con rueda, anterior, siguiente y hoy. Los controles de volumen usan el dispositivo multimedia predeterminado.

## Configuración

La versión 0.2 cambia el formato de 0.1. Usar la plantilla del repositorio; `scheme` se reemplaza por `style`. Los tamaños del dock se multiplican por el DPI del monitor. El tamaño solicitado se reduce para que quepan las aplicaciones, con desplazamiento si todavía no caben.

| Clave | Valores |
|---|---|
| `size`, `gap`, `margin`, `radius` | 22–72, 0–32, 0–180, 0–80 |
| `zoom`, `spread` | 1,0–2,3 veces; radio de 1–5 posiciones. Escribir decimales con punto. |
| `opacity`, `style` | 0.55–1.0; `glass`, `material`, `minimal` |
| `wallpaper`, `seed`, `dark` | Usar fondo, color `#RRGGBB` de reserva o manual, modo oscuro |
| `sync_taskbar`, `motion`, `clock`, `auto_hide`, `bar` | Booleanos. Con `motion = false` la escala cambia sin transición; `zoom = 1.0` la desactiva. |
| `monitor` | Índice desde cero; si falta el monitor se usa el principal |
| `replace_taskbar` | `false` por defecto. `true` oculta la barra de Windows durante la sesión con restauración mediante auxiliar. |
| `reserve_bar`, `all_displays` | Reserva superior de VEIL y barra superior por pantalla. Por defecto `true` y `false`. |
| `seconds`, `widgets` | Segundos en barra superior y acceso a Widgets en Sistema. Por defecto `false` y `true`. |
| `alignment` | `left`, `center` o `right` para el dock. |
| `group_windows`, `touch` | Agrupar ventanas por aplicación y tamaño mínimo de 48 unidades para iconos táctiles. Por defecto `true` y `false`. |
| `overview_hotkey` | Atajo global, por defecto `Ctrl+Alt+O`. Cadena vacía para desactivar. |
| `live_previews` | Booleano. Por defecto `true`. En `false` no registrar miniaturas. |
| `pinned` | Lista de rutas absolutas de confianza a `.exe` o `.lnk` |
| `hidden`, `order` | Rutas generadas al quitar y reordenar anclados. Restaurar desde el menú contextual. |

El TOML se relee cada dos segundos. Los anclados locales adicionales se conservan al restaurar el orden de Windows. Una aplicación desanclada sigue visible mientras tenga ventanas abiertas.

## Pruebas manuales pendientes

Probar arrastre con y sin ampliación, foco desde una ventana elevada, acceso al menú contextual, cambio de monitor con DPI distinto, retorno desde F11 y juegos, y actualizaciones de anclados sin reiniciar. Verificar el contraste sobre fondos muy claros y oscuros.
