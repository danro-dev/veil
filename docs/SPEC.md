# VEIL 0.2 · Contrato de uso

## Componentes

1. **Dock.** Una instancia por sesión. Centrado en el área útil del monitor elegido, por encima de la barra de tareas. Ocultar en pantalla completa si la ventana activa detectada coincide con los límites del monitor. El autoocultamiento al maximizar es opcional.
2. **Anclados.** Leer los accesos de Windows en orden, aplicar las preferencias locales y sumar las aplicaciones abiertas. Al pasar el puntero se muestra el nombre. Un punto significa una ventana, una línea corta varias y la línea de acento marca la activa.
3. **Ajustes.** Cristal, Material y Minimal; paleta clara u oscura, color del fondo o cinco acentos manuales. Los cambios se guardan al pulsar el control. Ante un error durante la edición conservar los últimos valores válidos y marcar la flor. Si hay un error al iniciar, informar y salir.
4. **Aplicaciones.** Combinar anclados y accesos directos de los menús Inicio de usuario y sistema, con búsqueda local.
5. **Ventanas.** Buscar por título o aplicación y activar la seleccionada. Windows puede denegar el foco; en ese caso se solicita atención.
6. **Controles y accesos.** RAM, batería si está disponible, teclas multimedia, accesos a Wi-Fi, Bluetooth, pantalla, sonido, energía, notificaciones, Explorador, Bloc de notas, calculadora, capturas, fondos y papelera. Los ajustes de hardware se abren en Windows.
7. **Barra superior.** Aplicación activa, hora, RAM y batería. A la izquierda abre Aplicaciones, al centro Ventanas y a la derecha Controles. Se superpone a la ventana activa, sin reservar espacio.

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
| `pinned` | Lista de rutas absolutas de confianza a `.exe` o `.lnk` |
| `hidden`, `order` | Rutas generadas al quitar y reordenar anclados. Restaurar desde el menú contextual. |

El TOML se relee cada dos segundos. Los anclados locales adicionales se conservan al restaurar el orden de Windows. Una aplicación desanclada sigue visible mientras tenga ventanas abiertas.

## Pruebas manuales pendientes

Probar arrastre con y sin ampliación, foco desde una ventana elevada, acceso al menú contextual, cambio de monitor con DPI distinto, retorno desde F11 y juegos, y actualizaciones de anclados sin reiniciar. Verificar el contraste sobre fondos muy claros y oscuros.
