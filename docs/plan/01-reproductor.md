# Entrega 1 · Reproductor de música (0.8)

[Volver al plan](README.md) · Tareas H03 y parte de E05

**Por qué aparece siempre.** `paint` en `src/bar.rs` dibuja tres botones fijos si hay lugar, sin preguntar si algo suena. Al pulsarlos, `Action::Media` simula la tecla multimedia con `keybd_event`. VEIL no sabe qué se reproduce, así que no puede ocultarlo.

**Resultado.** Sin música, la barra no muestra nada. Al sonar algo entra una píldora con portada, título y controles. Un clic abre una tarjeta con avance, volumen de esa aplicación y cambio entre reproductores.

## 1.0 Copia aislada para probar

Hace falta antes que nada: hoy no hay forma segura de probar en vivo con tu VEIL abierto.

**Archivos:** nuevo `src/paths.rs`; `src/main.rs`, `src/theme.rs`, `src/taskbar.rs`.

1. `paths.rs` con `static ISOLATED: OnceLock<bool>`, `pub fn isolate()` y `pub fn isolated() -> bool`.
2. En `main()`, antes de `set_current_dir`, reconocer `--aislado <carpeta>`: resolverla con `std::path::absolute`, crearla, usarla como carpeta de trabajo y llamar a `paths::isolate()`.
3. El nombre del mutex pasa a `Local\Veil.Native.Dock.Aislado` en ese modo.
4. Al final de `Config::load()`, si está aislado: `replace_taskbar = false`, `reserve_bar = false`, `overview_hotkey` vacío. Es un solo lugar y cubre también la relectura cada dos segundos.
5. `taskbar::restore()` y `Guard::start()` vuelven de inmediato si está aislado. Es lo importante: `restore()` avisa al proceso auxiliar de **cualquier** copia abierta.
6. Los títulos de ventana llevan el sufijo «· prueba».

**Prueba.** Con tu VEIL en uso, abrir y cerrar la copia tres veces. La barra de Windows sigue oculta, el proceso auxiliar original sigue vivo y `veil.taskbar.state` no cambia de fecha.

```powershell
.\build.cmd run --locked -- --aislado target\prueba
```

Para entregar un ejecutable final con el anterior en uso, Windows permite renombrarlo: pasá `target\release\veil.exe` a `veil-0.7.0.exe` y compilá.

## 1.1 Leer lo que suena

**Receta:** [leer_multimedia.rs](recetas/leer_multimedia.rs) y [controlar_multimedia.rs](recetas/controlar_multimedia.rs).
**Archivos:** nuevo `src/media.rs`; `Cargo.toml` suma a `windows` las características `Media_Control`, `Storage_Streams` y `Foundation_Collections`.

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Can { pub play: bool, pub pause: bool, pub next: bool, pub previous: bool, pub seek: bool, pub shuffle: bool, pub repeat: bool }

#[derive(Clone)]
pub struct Session {
    pub id: String,                  // aplicación + orden entre las de la misma aplicación
    pub app: String,                 // SourceAppUserModelId
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub can: Can,
    pub position: f64,               // segundos en el instante `stamp`
    pub length: f64,
    pub rate: f64,
    pub stamp: Instant,
    pub heard: bool,                 // VEIL la vio sonar alguna vez
    pub since: Instant,              // último paso entre sonar y pausar
    pub cover: Option<Arc<Cover>>,
}
pub struct Cover { pub key: u64, pub side: i32, pub pixels: Vec<u8> }   // BGRA premultiplicado
pub enum Order { Toggle(String), Next(String), Previous(String), Seek(String, f64), Choose(Option<String>) }
```

1. Un hilo con COM multihilo, como el de `Sampler` en `src/monitor.rs`. Es el único dueño de los objetos de Windows.
2. Un solo canal de entrada: `enum Wake { Changed, Order(Order) }`. Los avisos de Windows llegan en hilos suyos y solo envían `Changed`; nunca leen ni bloquean.
3. Suscribirse a `SessionsChanged` y `CurrentSessionChanged` del gestor y, por sesión, a `PlaybackInfoChanged`, `MediaPropertiesChanged` y `TimelinePropertiesChanged`. Al cambiar la lista, quitar los registros viejos con sus `Remove…`.
4. Al despertar, vaciar el canal con `try_iter` y leer una sola vez. Una canción nueva dispara cuatro o cinco avisos.
5. Esperar con `recv_timeout`: 5 s si hay sesiones, 60 s si no. Es una red por si se pierde un aviso.
6. Guardar el resultado en `Arc<Mutex<State>>` y avisar con `PostMessageW(dock, WM_APP + 2, 0, 0)`. Están ocupados `WM_APP + 1` y `WM_APP + 12`. Atenderlo al comienzo de `Ui::handle`.
7. No comparar objetos de sesión entre lecturas: identificarlas por aplicación y orden.
8. `Action::Player(Order)` nueva en `src/panel.rs`, que `action()` pasa a este hilo. `Action::Media(u8)` queda como reserva para cuando no hay sesión.
9. **Tiempo.** Windows no actualiza la posición mientras suena; en la prueba quedó en 2,3 s tras reanudar. Sumar lo transcurrido desde `LastUpdatedTime`, por la velocidad, y acotar a la duración. Descartar esa fecha si es futura o si lo transcurrido supera la duración.
10. **Portada.** Máximo 4 MB. Decodificarla aquí a 256 × 256 (1.3) y guardar píxeles, no un objeto de GDI+: `Image` no se puede pasar entre hilos. `key` es el resumen de los bytes originales. Conservar solo las de las sesiones vivas. Algunas aplicaciones publican el título antes que la portada: si falta, reintentar una vez a los 400 ms. `decode` llega en 1.3: hasta entonces, `cover` queda en `None`.
11. Ningún error corta el hilo. Una sesión que falla se omite en esa lectura.

**Privacidad.** Títulos y artistas quedan en memoria. No van a archivos, registros ni diagnóstico.

**Prueba.** Con [sesion_de_prueba.rs](recetas/sesion_de_prueba.rs): aparece, se pausa y desaparece al cerrarse, cada cambio en menos de 300 ms. Unitarias para el cálculo del tiempo: pausada, en marcha, pasada del final y con fecha inválida.

## 1.2 Mostrarlo solo cuando corresponde

**Claves:** `bar_media = "auto"` (`auto`, `always`, `never`), `media_rest = 5` (minutos, 0–60), `media_ignore = []` (identificadores de aplicación).

| Modo | Sin sesión | Sonando | En pausa |
|---|---|---|---|
| `auto` | Nada | Se ve | Se ve hasta `media_rest` minutos, si VEIL la escuchó sonar |
| `always` | Los tres botones de hoy | Se ve | Se ve |
| `never` | Nada | Nada | Nada |

La condición de haberla escuchado evita que un video pausado hace horas en el navegador aparezca al iniciar VEIL.

1. Función pura `media::shown(mode, session, now, rest) -> bool`, con una prueba por celda de la tabla.
2. Elección: la fijada a mano, si sigue viva; si no, la que suena y cambió última; si ninguna suena, la actual de Windows.
3. `media_rest` necesita revisión periódica solo cuando hay una sesión en pausa: hacerla en `refresh()`.
4. Con esto solo ya se arregla lo que molesta: condicionar el bloque actual de tres botones a `shown`. Después 1.6 lo reemplaza.

**Prueba.** Abrir VEIL sin música: no hay botones y el espacio lo ocupa el título de la aplicación activa. Iniciar la sesión silenciosa: aparecen. Cerrarla: se van.

## 1.3 Dibujar imágenes

**Receta:** [imagen_en_memoria.rs](recetas/imagen_en_memoria.rs). **Archivo:** `src/draw.rs`.

```rust
pub struct Image { image: *mut GpBitmap, pub w: i32, pub h: i32 }   // Drop con GdipDisposeImage
pub fn decode(bytes: &[u8], side: i32) -> Option<Vec<u8>>           // en el hilo de media.rs
impl Image { pub fn new(pixels: &[u8], from: i32, side: i32) -> Self }  // en el hilo de ventanas
impl Canvas { pub fn image(&self, i: &Image, area: [i32; 4], r: i32) }
```

1. `decode` reduce a 256 píxeles sobre un `Vec<u8>` propio, con `GdipCreateBitmapFromScan0`, igual que `Canvas::new`. El hilo de ventanas crea después una `Image` por tamaño (uno por escala de monitor y otro para la tarjeta) y la guarda por `(key, lado)`. Rechazar más de 4096 píxeles de lado antes de reducir.
2. Redondear rellenando un trazado con la imagen como textura. Un recorte deja las esquinas dentadas.
3. Usar `WrapModeTileFlipXY` al reducir y en la textura. Sin eso el borde sale semitransparente; se vio en la prueba.
4. Orden de las transformaciones: mover y después encoger, con `MatrixOrderPrepend`.
5. Contorno interior de 1 píxel con `t.soft(0.12)` para que una portada blanca no se funda con el fondo.
6. `sample` hoy abre un archivo. Separar el conteo de color en `fn dominant(img: *mut GpImage) -> Option<u32>` y llamarla desde ambos.

**Prueba.** Unitaria con un PNG generado en memoria: esquina transparente, centro opaco y borde derecho opaco a escalas 1, 1,25 y 1,5. Bytes corruptos y archivo vacío devuelven `None`.

## 1.4 Volumen por aplicación

**Documentado.** La lectura se comprobó con dos sesiones; el cambio no se ejecutó. **Archivos:** nuevo `src/mixer.rs`; característica `Win32_Media_Audio`.

1. `IMMDeviceEnumerator` → salida predeterminada → `IAudioSessionManager2` → sesiones → `IAudioSessionControl2::GetProcessId` y `ISimpleAudioVolume`.
2. Agrupar por aplicación: un navegador reparte su audio entre varios procesos. Usar la ruta del ejecutable, y para apps empaquetadas el identificador, igual que `collect` en `src/shell.rs`.
3. Aplicar el valor a todas las sesiones del grupo. Rueda: pasos de 2 %.
4. Leer solo con la tarjeta abierta o el puntero sobre la píldora. La entrega 8 reutiliza este archivo para el mezclador.

**Prueba.** Unitaria del agrupado con identificadores inventados. En vivo, únicamente sobre la sesión silenciosa propia.

## 1.5 La tarjeta

**Archivos:** `src/panel.rs`, `Page::Media`; `src/main.rs`.

Medidas lógicas, 404 × 250, o 300 de alto si hay más de una sesión:

| Elemento | Área `[x, y, ancho, alto]` |
|---|---|
| Portada, radio 14 | `[18, 54, 112, 112]` |
| Título, 16 en negrita | `[146, 54, 240, 28]` |
| Artista, 13 secundario | `[146, 82, 240, 24]` |
| Icono y nombre de la aplicación, 12 | `[146, 106, 240, 22]` |
| Aleatorio, anterior, central, siguiente, repetir | `[146 + 48·i, 132, 44, 36]` |
| Transcurrido, deslizador, restante | `[18, 182, 44, 24]`, `[70, 182, 264, 24]`, `[342, 182, 44, 24]` |
| Silenciar, volumen de la aplicación, valor | `[18, 212, 36, 28]`, `[70, 212, 264, 28]`, `[342, 212, 44, 28]` |
| Reproductores, hasta 3 | `[18 + 124·i, 256, 118, 34]` |

1. `Page::size` es fijo por página. Agregar `Panel::size(&self)`, que mira la cantidad de sesiones, y usarlo en `card_layout`, en `Panel::paint` y en `b_w`.
2. Sumar `Page::Media` a la lista de páginas sin pestañas, junto a Calendario y Red, con título «Música».
3. Los botones no admitidos no se dibujan; los demás conservan su sitio para no saltar entre canciones.
4. Generalizar los deslizadores. `tracks` y `held` guardan hoy un `Knob`: pasar a `enum Slider { Size(Knob), Seek, App }`. `Seek` muestra el destino al arrastrar y **envía al soltar**; `App` aplica en vivo. Esc cancela, como hoy. **La pérdida de captura hoy guarda** (`end_slide(true)`): está bien para una medida, pero en `Seek` tiene que cancelar para no saltar la canción sin querer.
5. Los números de tiempo son botones: transcurrido retrocede 10 s, restante adelanta 10 s. Así funciona con teclado y con F6 sin arrastrar.
6. Acento de la portada en el deslizador y el botón central, solo si alcanza 3:1 contra el panel. Si no, el acento del tema. Clave `media_accent = true`.
7. Abrirla debajo de la píldora con el mecanismo de `panel_anchor`. Mientras está abierta, repintar cada segundo.
8. Si la sesión desaparece, mostrar «Nada en reproducción» y cerrar a los 3 s. No cambiar de reproductor bajo el puntero.

**Prueba.** Sumarla a `preview()` con una sesión inventada y portada generada. Con dos sesiones de prueba, pausar una no afecta a la otra. Recorrerla completa con Tab y con F6.

## 1.6 La píldora de la barra

**Archivos:** `src/bar.rs`; `src/main.rs` en `topbar` y `show_hint`.

```text
[portada] Título de la canción      ⏮  ⏸  ⏭
══════════════──────────────────────────────   ← avance, 2 px
```

1. Sumar `media: Option<&media::Session>` y `media_in: f32` a `bar::State`. Cada barra de monitor secundario recibe lo mismo.
2. Reemplazar el bloque que empieza en `let x = from - gap - media;`. Botones según `can`: Anterior solo si `previous`; Siguiente solo si `next`; el central muestra Pausa `\u{e769}` si suena y Reproducir `\u{e768}` si no.
3. Repartir el lugar entre `left + px(150)` y `from - gap`, en este orden: portada, título y botones; portada y botones; portada y central; nada. El título mide su texto con tope en `media_title`, clave nueva de 60 a 360 con valor 180. Por debajo de 48 unidades no se muestra.
4. Portada cuadrada de lado `m.icon`, centrada como los iconos de ventana: nunca supera la franja. Sin portada, el icono de la aplicación; sin aplicación reconocida, `\u{e8d6}`.
5. Para reconocer la aplicación, buscar en `apps` la entrada cuya `key` coincida en minúsculas con `app`, o cuyo ejecutable tenga ese nombre.
6. Avance: `p.b.rect` de 2 píxeles físicos al pie, con el acento. Empieza y termina a un radio de los extremos de la píldora, así no hace falta recortar. Solo si `length > 0`.
7. Repintar por el avance como mucho una vez por segundo y solo si se movió un píxel. Nada de texto que se desplaza ni ecualizador animado: gastan energía para no decir nada.
8. Clics sobre portada o título: izquierdo abre `Page::Media`, derecho muestra la aplicación. Rueda encima: volumen de esa aplicación (1.4).
9. `show_hint` muestra «Título · Artista» completo.
10. Aparición y salida con un `motion::Presence` nuevo en `Ui`, avanzado en `frame()`. El ancho se multiplica por su avance; hoy `ease` es privada, agregar `pub fn amount(&self) -> f32`. Las ventanas del centro no se mueven. Con `motion = false`, sin transición.

**Prueba.** Sumar una comprobación vertical, que hoy no existe: portada y avance dentro de la píldora con alto 18, 22 y 48. Ampliar `controls_never_overlap` con seis casos: sin sesión, solo central, todos los botones, título de 200 caracteres, título vacío y avance a la mitad de la entrada. Con ventanas y sin ellas, en los cinco anchos actuales.

## 1.7 Unificar el resto

1. En Controles, la fila de iconos muestra el estado real y abre la tarjeta. En Accesos, retirarla: está repetida.
2. Buscador: «Pausar *título*», «Siguiente canción» y «Abrir reproductor» solo si hay sesión.
3. Personalización → Barra: segmento «Música» con Automático, Siempre y Nunca. En esa sección quedan unas 70 unidades libres: las demás claves de esta entrega se editan en el archivo hasta 3.4.

## 1.8 La misma regla para lo demás

El reproductor no es lo único que aparece sin decir nada:

- Batería, `bar_battery = "auto"`: ocultar si `power` es «CA», es decir, un equipo sin batería.
- Idioma, `bar_language = "auto"`: ocultar si `GetKeyboardLayoutList` devuelve una sola distribución.
- Red: siempre visible, sin clave. Con conexión normal, icono secundario; el acento queda para cuando falta.

Ambas claves admiten `auto` y `always`, y pasan a los módulos de 3.6.

## Cierre de la entrega

- Un minuto sin música: cero repintados de la barra causados por `media.rs`, con un contador en compilación de depuración.
- Un minuto sonando, con la tarjeta cerrada: menos de 1 % de un núcleo sobre el reposo. Comparar el campo `CPU` de `Get-Process -Id <copia de prueba>` al empezar y al terminar.
- Spotify, el navegador y el reproductor de Windows, probados por la persona. Anotar qué publica cada uno.
