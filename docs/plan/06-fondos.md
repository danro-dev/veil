# Entrega 6 · Fondos y escenas HTML (0.13)

[Volver al plan](README.md) · Tareas K05, K06

Dos cosas distintas con dos riesgos distintos. El **gestor de fondos** usa la API pública de Windows. Las **escenas HTML** necesitan un navegador incrustado y una ventana debajo de los iconos, algo que Windows no ofrece oficialmente.

## 6.1 Gestor de fondos

**Documentado; solo se leyó la cantidad de monitores.** **Archivos:** nuevo `src/wallpaper.rs` y `Page::Backgrounds`. API: `IDesktopWallpaper`, en `Win32_UI_Shell`.

1. Hilo propio. `GetMonitorDevicePathCount`, `GetMonitorDevicePathAt`, `GetMonitorRECT`, `GetWallpaper` y `GetPosition` para saber qué hay.
2. Biblioteca: `[wallpapers] folders = []`, más las imágenes agregadas a mano. Leer JPG, PNG, BMP y, si Windows lo decodifica, HEIC, AVIF y WebP mediante `IShellItemImageFactory`, que ya se usa para iconos.
3. Miniaturas de 320 × 180 en `cache/fondos/`, con nombre por ruta, tamaño y fecha. Dos hilos como máximo, solo las visibles.
4. Cada tarjeta muestra la imagen y los cinco colores de 4.9. Al elegirla, VEIL se pinta con esa paleta **sin cambiar el fondo**. «Aplicar» llama a `SetWallpaper`; «Cancelar» vuelve.
5. Por monitor o el mismo en todos. Ajustes: rellenar, ajustar, estirar, centrar, mosaico, extender, con `SetPosition`.
6. Presentación: carpeta, intervalo desde 1 minuto y orden al azar con `SetSlideshow` y `SetSlideshowOptions`; la mantiene Windows aunque VEIL esté cerrado.
7. Por momento del día: hasta cuatro imágenes con hora. Eso lo hace VEIL.
8. **Antes del primer cambio** guardar el fondo, la posición y la presentación en `copias/fondo-original.toml`. «Volver al que tenía» siempre visible.
9. Desenfocar u oscurecer: generar una copia en `cache/`, nunca modificar el original.
10. Si hay otro gestor de fondos animados, avisar y no pelear por el escritorio. En este equipo LiveWall crea la clase `livewall_wall` dentro de `Progman`.

**Prueba.** Unitarias de caché y de horario, incluido el cruce de medianoche. Aplicar un fondo de verdad, solo con permiso de la persona y restaurando al terminar.

## 6.2 Puerta: ¿funciona debajo de los iconos?

**Comprobar primero.** Es la única parte del plan cuyo diseño puede cambiar. La página dentro de una ventana propia ya funciona; colgarla del escritorio no se probó.

**Lo que se vio en el build 26300**, solo leyendo. `Progman` contiene, de arriba hacia abajo: `SHELLDLL_DefView` con los iconos, la ventana de LiveWall y `WorkerW`. En versiones anteriores, los iconos vivían en un `WorkerW` aparte después de enviar el mensaje `0x052C`. Hay que admitir ambas estructuras.

Armar `experimentos/` fuera del ejecutable, con permiso de la persona y LiveWall cerrado por ella:

1. Ventana hija de `Progman`, ubicada con `SetWindowPos` justo debajo de `SHELLDLL_DefView`, de un color liso. ¿Se ve detrás de los iconos? ¿Se seleccionan y arrastran?
2. Lo mismo con el visual de [escena_html.rs](recetas/escena_html.rs).
3. Reiniciar Explorer, cambiar la resolución, `Win + D`, vista de tareas y dos escritorios virtuales.
4. Medir 60 s: CPU, GPU, memoria y cuadros.

| Resultado | Camino |
|---|---|
| Todo bien | 6.3 en adelante |
| Se ve, pero falla al reiniciar Explorer | Recrear con `TaskbarCreated` y volver a probar |
| WebView2 no se dibuja ahí | Dibujar la escena en una ventana normal al fondo, `HWND_BOTTOM`. Tapa los iconos: ofrecerlo como «escritorio limpio» |
| Nada estable | Dejar las escenas para la vista de reposo (7.3) y los widgets. El trabajo de 6.4 a 6.7 sirve igual |

## 6.3 Proceso aparte

**Receta** para el contenido. **Archivos:** `src/bin/veil-scene.rs`, `src/scene.rs`. Dependencias: `webview2-com = "0.39"` y `serde_json = "1"`, ya descargadas en este equipo. `veil.exe` no los usa: solo el ejecutable de la escena.

`veil.exe` **no** carga WebView2. Así la barra no puede colgarse por una página y cerrar la escena devuelve la memoria.

1. `veil.exe` abre `veil-scene.exe --escena <carpeta> --monitor <id>` con entrada y salida redirigidas. Un mensaje JSON por línea. Si se corta la entrada, el proceso termina solo.
2. Meterlo en un `Job Object` con cierre automático, para que nunca quede huérfano.
3. Una ventana y un controlador por monitor, compartiendo el entorno.
4. Datos del navegador en `cache/webview/`. Jamás el perfil de Edge de la persona.
5. Si termina tres veces en un minuto, se apaga la escena, queda el fondo de Windows y se avisa.
6. Verificar que WebView2 esté instalado leyendo su versión. Si falta, explicar y enlazar a Microsoft; no descargarlo por cuenta propia.

**Ratón.** Debajo de los iconos no llegan movimientos. Registrar entrada cruda con `RegisterRawInputDevices` y `RIDEV_INPUTSINK`; al recibirla, tomar la posición y reenviar con `SendMouseInput` solo si `WindowFromPoint` es el escritorio. **No usar ganchos globales de bajo nivel:** agregan demora al ratón de todo el sistema. Los clics, apagados de fábrica, porque también los reciben los iconos. Tope de 60 envíos por segundo.

**Teclado.** Nunca. Una escena no puede leer lo que escribís.

## 6.4 Formato de una escena

```text
lluvia/
  escena.toml
  index.html
  vista.jpg        ← obligatoria, 640 × 360
```

```toml
format = 1
id = "lluvia"
name = "Lluvia en la ventana"
author = "VEIL"
version = "1.0"
entry = "index.html"
permissions = ["mouse", "theme", "media"]   # mouse, clicks, theme, media, system, spectrum
fps = 30                                    # 15, 30 o 60

[[option]]
id = "fuerza"
label = "Fuerza de la lluvia"
kind = "range"                              # range, color, choice, toggle, text, image
min = 0
max = 100
value = 40
```

VEIL genera solo el panel de opciones, con los mismos controles de Personalización. Cada opción cambia en vivo.

**Lo que recibe la página**, por `window.chrome.webview` y un ayudante `veil.js` incluido:

```js
veil.on("tema",    t => {})   // colores, claro u oscuro
veil.on("opcion",  o => {})   // { id, value }
veil.on("musica",  m => {})   // título, artista, sonando, avance; portada como dato local
veil.on("sistema", s => {})   // cpu, memoria, batería, cada 2 s
veil.on("ritmo",   b => {})   // 32 bandas, 30 por segundo
veil.on("pausa",   p => {})   // guardar estado antes de cerrar
```

Solo se envía lo que figura en `permissions`, y la persona lo ve antes de activar la escena.

## 6.5 Encierro

Una escena es código de un tercero. **Receta** para la red; el resto, documentado.

1. Carpeta servida como `https://escena.veil/` con `SetVirtualHostNameToFolderMapping` y `DENY_CORS`.
2. `AddWebResourceRequestedFilter("*")` y respuesta 403 para todo lo que no sea ese origen. **No hay permiso de red.** Una escena que ve tu música y tu ratón no tiene por qué poder contarlo afuera.
3. Cancelar navegación, ventanas nuevas, descargas, diálogos y todo `PermissionRequested`: cámara, micrófono, ubicación, avisos.
4. Apagar herramientas de desarrollo, menú contextual, zoom, atajos y `AreHostObjectsAllowed`. Encender las herramientas solo con `--desarrollo`.
5. Al importar: tamaño máximo de 200 MB, rutas dentro de la carpeta, sin enlaces simbólicos, extensiones permitidas y `entry` existente. Copiar a `escenas/`.
6. Los textos de música o de la página se tratan como datos: escribirlos con `textContent` en las escenas propias.

**Prueba.** Escena hostil incluida en las pruebas: intenta red, ventana nueva, `file://`, cámara, bucle infinito y 4 GB de memoria. Las cuatro primeras se niegan; las dos últimas terminan el proceso y la barra no se entera.

## 6.6 Cuándo se detiene

| Situación | Acción |
|---|---|
| Monitor cubierto en más del 95 % | `SetIsVisible(false)` y `TrySuspend`; medido en menos de 1 ms |
| Cubierto más de 60 s | Cerrar el proceso. Medido: suspenderlo libera casi nada |
| Pantalla completa, juego o presentación | Cerrar enseguida |
| Batería | Según `[scenes] battery = "pause"`: pausar, 15 cuadros o seguir |
| Ahorro de energía, sesión bloqueada o remota | Cerrar |
| Movimiento reducido en Windows | Mostrar `vista.jpg` fija |
| Vuelve a verse | Abrir; tardó 0,45 s. Mientras, se ve el fondo de Windows |

Si una escena supera 15 % de GPU durante 30 s, bajar a la mitad los cuadros y avisar una sola vez. «Rendimiento» en el panel muestra el consumo real de cada una.

## 6.7 Escenas de fábrica

| Escena | Qué hace | Permisos |
|---|---|---|
| Aurora | Degradado vivo con los colores del tema | tema |
| Constelación | Puntos que se unen cerca del puntero | tema, ratón |
| Lluvia | Gotas sobre tu propia imagen; el puntero las aparta | ratón |
| Reloj | Hora tipográfica enorme, tres diseños | tema |
| Vinilo | Portada girando con el avance, vacío si no hay música | música, tema |
| Ondas | Barras al ritmo | ritmo, tema |
| Profundidad | Tus capas PNG con paralaje | ratón |
| Video | MP4 o WebM propio, en bucle y sin sonido | ninguno |

- Escribirlas a mano, en un archivo, sin bibliotecas. WebGL para Aurora y Lluvia, lienzo 2D para el resto.
- Respetar `prefers-reduced-motion` y los cuadros del manifiesto.
- **Ondas** requiere leer el audio que suena, con WASAPI en modo `loopback`, dentro de `veil-scene`. Se calculan 32 bandas y se descarta el audio. Permiso aparte, apagado y explicado.

## 6.8 Galería y creación

1. Pestañas Imágenes, Escenas y Presentación. En Escenas, tarjetas con `vista.jpg`, permisos y consumo medido.
2. «Crear escena» copia una plantilla comentada a `escenas/`, la abre en el editor y recarga al guardar.
3. `docs/ESCENAS.md` para quien quiera hacer las suyas, con la API de 6.4.
4. Compartir es exportar la carpeta. **Sin catálogo en línea en la 1.0:** repartir contenido de terceros obliga a revisarlo y a retirar lo dañino.

## Al terminar

Actualizar el README, que hoy dice «No necesita Python, Qt ni WebView», y `AGENTS.md`, solo si la persona aprobó la excepción. Decisión 009 en `ARCHITECTURE.md` con las mediciones de 6.2.
