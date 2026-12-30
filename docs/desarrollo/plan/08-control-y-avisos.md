# Entrega 8 · Controles, avisos y automatismos (0.15)

[Volver al plan](README.md) · Tareas H01, H02, H04 a H06, I03, I04, C06, F06

Los mosaicos de Controles parecen interruptores y solo abren la configuración de Windows. Esta entrega los vuelve reales donde se puede y, donde no, los muestra como lo que son: enlaces.

## 8.1 Controles de verdad

**Archivo:** `src/panel/controls.rs` y nuevo `src/quick.rs`.

> **Cambió en la 1.1.** Modo avión, luz nocturna, salida de audio y conectar Bluetooth se resuelven dentro de VEIL, a pedido de quien lo usa. Los motivos y los cuidados están en la [decisión 016](../ARCHITECTURE.md#decisión-016--resolverlo-adentro).

| Control | Vía | Estado |
|---|---|---|
| Volumen general | Core Audio, en `system.rs` | Funciona; pasar de botones a deslizador |
| Volumen por aplicación | `mixer.rs`, de 1.4 | Lectura comprobada |
| Wi-Fi y Bluetooth | `Windows.Devices.Radios` | Lectura y acceso comprobados. `SetStateAsync` sin ejecutar |
| Brillo del panel | WMI, `WmiMonitorBrightness` y `WmiMonitorBrightnessMethods` | Lectura comprobada en este equipo |
| Brillo de monitores externos | `SetVCPFeature` por DDC/CI | Comprobar primero; muchos monitores no responden |
| Claro u oscuro de VEIL | 4.2 | Propio |
| Modo avión, luz nocturna, salida de audio, transmitir | Sin API pública | Abrir Windows, con flecha ↗ |

1. Mosaico con dos zonas: el cuerpo cambia el estado; la flecha abre el detalle.
2. **El interruptor muestra el estado leído, no el pedido.** Al pulsar queda en curso hasta que Windows confirme. Si a los 3 s no lo hizo, vuelve y lo dice.
3. Apagar Wi-Fi o Bluetooth con dispositivos en uso pide confirmación: puede cortar el teclado o el ratón.
4. Un control que no existe en el equipo no se dibuja.
5. Editable: orden, tamaño y cuáles se ven, con el mismo modo edición de 3.6.
6. Bluetooth: batería de los auriculares cuando Windows la publique. Conectar y desconectar, por ahora, en Windows.

**Prueba.** Unitarias de los tres estados con un proveedor inventado. En vivo, la persona pulsa: una prueba automática no apaga radios.

## 8.2 Mezclador

Página con una fila por aplicación que suena: icono, nombre, nivel, silencio y medidor. El medidor usa `IAudioMeterInformation` y solo con la página abierta. Rueda sobre una fila, pasos de 2 %. Abajo, «Cambiar salida en Windows ↗».

No implementar el cambio de salida con `IPolicyConfig`: es una interfaz no documentada y puede romperse con una actualización.

## 8.3 Indicador de volumen y brillo

**Archivo:** nuevo `src/osd.rs`. Una píldora que aparece al cambiar volumen, brillo, bloqueo de mayúsculas o canción.

1. Una sola superficie: varias pulsaciones actualizan la misma. Sale a los 1,2 s.
2. Avisos con `IAudioEndpointVolumeCallback`, no consultando.
3. **Windows seguirá mostrando el suyo.** No hay forma admitida de apagarlo. Por eso, de fábrica, el de VEIL aparece solo con cambios hechos desde VEIL y ofrece «Mostrar siempre» con la advertencia.
4. Posición, tamaño y estilo configurables: barra, círculo o número. Deja pasar los clics y no aparece en pantalla completa.

## 8.4 Avisos

**Receta:** [avisos_sin_paquete.rs](recetas/avisos_sin_paquete.rs). La [documentación de `UserNotificationListener`](https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/notification-listener) pide una capacidad de paquete, pero en este equipo un ejecutable común tuvo acceso y leyó la lista en 184 ms. **No admite el aviso de cambios:** suscribirse a `NotificationChanged` falla con `0x80070490`. No es una vía garantizada: si deja de responder, la página ofrece abrir los avisos de Windows. Característica `UI_Notifications_Management`.

Leer en un hilo propio: cada 5 s con la función encendida, cada 1 s con la página abierta, nunca con la sesión bloqueada. Comparar por `Id`. Apagada de fábrica.

1. Pedir el acceso cuando se abre la página por primera vez, no al iniciar. Consultar `GetAccessStatus` antes de cada uso: si se revoca, la lista llega vacía sin error.
2. Agrupar por aplicación. Descartar uno o todos. Contenido oculto hasta pasar el puntero, si se elige.
3. Punto con cantidad en el icono del dock. Es la cantidad de avisos, no la insignia de la aplicación; nombrarlo así.
4. No mostrar globos propios: duplicaría los de Windows.
5. Nada en disco.

## 8.5 Espacios de trabajo

La función que más diferencia a VEIL: **un botón arma tu escritorio.**

```toml
[[spaces]]
name = "Trabajo"
profile = "cristal"
[[spaces.windows]]
app = "…"                 # identificador de aplicación
screen = "…"
area = [0.0, 0.0, 0.6, 1.0]   # fracciones del área útil
```

1. «Guardar como espacio» toma las ventanas visibles, su monitor y su posición relativa. **No guarda títulos ni documentos.**
2. Al abrir: reutiliza las que ya están, inicia las que faltan y ubica cada una cuando aparece su ventana. Hasta 10 s por aplicación, con progreso y cancelar.
3. Mover con `SetWindowPos` descontando el borde invisible, que `shell::frame` ya sabe leer. Las ventanas de administrador no se pueden mover: indicarlo.
4. Deshacer devuelve todas las posiciones previas.
5. Aplicaciones con tamaño fijo o una sola instancia: respetar lo que hagan.
6. Se abren desde la flor, el buscador, un atajo o una regla.

**Disposiciones rápidas:** `Ctrl + Alt` + flechas y un selector con mitades, tercios, cuartos y principal con pila. Convive con Snap; no lo reemplaza. Espacio entre ventanas configurable, de 0 a 24.

**Prueba.** Unitarias del cálculo con dos monitores de escalas distintas. En vivo, tres ventanas de prueba propias.

## 8.6 Reglas

«Cuando pase esto, hacé aquello», sin programar.

| Cuando | Entonces |
|---|---|
| Es una hora, o de una hora a otra | Cambiar perfil o tema |
| Se activa una aplicación | Abrir un espacio |
| Se conecta una pantalla | Cambiar fondo o escena |
| Queda poca batería, o se desconecta | Ocultar dock o barra |
| Se conecta una red conocida | Mostrar un aviso |
| No tocás nada por un rato | Vista de reposo |

1. `decide(reglas, situación) -> Vec<Cambio>`, función pura. Se evalúa con los avisos de 2.7, sin consultar.
2. Al dejar de cumplirse, vuelve lo anterior, salvo que la persona haya cambiado algo mientras tanto. Lo hecho a mano gana.
3. Cada cambio muestra qué regla lo causó y permite pausarla.
4. Sin comandos ni guiones. Máximo de un cambio por regla cada 5 s, para evitar parpadeos.
5. Incluir cuatro de ejemplo, apagadas.

## 8.7 Herramientas cortas

- **Carpetas en el dock:** abren una grilla o un abanico con su contenido, ordenado por fecha. Descargas es la primera candidata.
- **Papelera:** muestra si tiene algo con `SHQueryRecycleBinW`. Vaciar pide confirmación siempre.
- **Separadores** y accesos a acciones del catálogo.
- **Esquinas activas:** vista general, reposo, lanzador, escritorio. Con 200 ms de espera y sin actuar al arrastrar ni en pantalla completa.
- **Mantener despierto** 30 min, 1 h o hasta apagarlo, con `SetThreadExecutionState`. Icono visible mientras dure.
- **Temporizador y pomodoro** en la píldora del reloj.
- **Cuentagotas:** lupa, clic copia `#rrggbb`. Se lee solo el píxel elegido.
- **Notas rápidas** con atajo, las mismas de 7.2.
- **Buscar en menús de VEIL** desde cualquier panel con `Ctrl + K`.

## 8.8 Juegos y presentaciones

Con pantalla completa o presentación: sin temporizadores, escenas ni avisos, y dock y barra ocultos. Medir que VEIL quede en 0 repintados. Lista de aplicaciones que lo activan aunque estén en ventana.

## Lo que no se hace

- Leer insignias de otras aplicaciones, ni deducir progreso por el color de un icono.
- Inyectar código en Explorer o en otras aplicaciones.
- Ganchos globales de teclado o ratón.
- Un gestor de mosaico completo: las tareas D01 a D06 siguen siendo una integración opcional.
- Un asistente con IA dentro de la 1.0. Envía datos afuera, tiene costo y no arregla nada de lo anterior.
