# Entrega 7 · Widgets y vista de reposo (0.14)

[Volver al plan](README.md) · Tarea I05 y parte de K06

## 7.1 Base de los widgets

**Archivos:** nuevos `src/desk.rs` y `src/desk/*.rs`. Dibujados con `Canvas`, sin navegador.

**Comprobar primero.** Una ventana por capas al fondo del orden (`HWND_BOTTOM`), sin foco y sin aparecer en `Alt + Tab`. Ver qué hace `Win + D`: si la oculta, volver a mostrarla al recibir el cambio de ventana activa al escritorio. Este camino usa solo funciones públicas. **No colgar los widgets de `Progman`.**

```rust
pub trait Widget {
    fn kind(&self) -> &'static str;
    fn sizes(&self) -> &'static [(i32, i32)];          // en celdas de 88 unidades
    fn paint(&mut self, ui: &mut Painter, data: &Data);
    fn every(&self, data: &Data) -> Option<Duration>;  // None: solo si algo cambia
    fn options(&self) -> Vec<Opt>;                     // panel automático, como las escenas
}
```

```toml
[[desk]]                  # la clave `widgets` ya existe y es otra cosa: el acceso a Windows
id = "a1"
kind = "clock"
screen = "…"              # identificador estable del monitor
cell = [0, 0]
size = "medium"
options = { style = "big", seconds = false }
```

1. Grilla de 88 unidades con 12 de separación. Posición en celdas, no en píxeles: sobrevive a cambios de resolución y escala. Si no entra, se corre al hueco libre más cercano sin perder el lugar original.
2. **Modo edición** desde el clic derecho en un widget o Personalización → Escritorio: aparece la grilla, se arrastra con guía, se cambia de tamaño desde la esquina y una bandeja ofrece los disponibles. Esc cancela, Enter guarda. Con teclado, flechas mueven y `Ctrl` + flechas cambian el tamaño.
3. Fuera de ese modo están fijos. Un clic actúa sobre su contenido.
4. Fondo: cristal, placa sólida o solo texto. El texto suelto lleva sombra suave y elige claro u oscuro según el fondo que tiene detrás.
5. Se detienen cubiertos, en pantalla completa, con la sesión bloqueada y con ahorro de energía. Reutilizar 6.6.
6. Un solo temporizador, alineado al minuto. El segundero solo despierta al widget que lo muestra.
7. Un widget que falla se reemplaza por una placa con «Reintentar» y «Quitar». Los demás siguen.

**Prueba.** Unitarias de la grilla: choque, monitor desconectado, vuelta. Con seis widgets sin segundos: menos de 0,1 % de CPU en reposo. Veinte `Win + D` seguidos.

## 7.2 Widgets de fábrica

| Widget | Tamaños | Contenido | Se actualiza |
|---|---|---|---|
| Reloj | 1×1, 2×1, 4×2 | Cuatro diseños, segunda zona | Por minuto |
| Calendario | 2×2 | Mes, semana desde lunes o domingo | Por día |
| Música | 2×1, 4×1, 2×2 | La tarjeta de 1.5 | Al cambiar |
| Sistema | 2×1, 2×2 | CPU, memoria, disco y red, con curva de 60 s | 2 s |
| Batería | 1×1, 2×1 | Porcentaje y tiempo restante | Al cambiar |
| Notas | 2×2, 4×2 | Texto simple, guardado a los 500 ms | Al escribir |
| Tareas | 2×2, 2×4 | Lista con marca y arrastre | Al cambiar |
| Accesos | 2×1, 4×1 | Aplicaciones y carpetas | Al cambiar |
| Fotos | 2×2, 4×2 | Carpeta elegida | De 1 a 60 min |
| Cuenta atrás | 2×1 | Temporizador, pomodoro o fecha | Por segundo, solo activo |
| Clima | 2×1, 4×1 | Ver abajo | 30 min |
| Escena | libre | Una escena HTML de 6.4 en recuadro | Según 6.6 |

**Notas y Tareas:** un archivo de texto por nota en `notas/`. Escribir abre el widget con foco; Esc termina. Deshacer dentro de la nota. Quitar el widget no borra la nota.

**Clima:** es el único que sale a Internet, así que está apagado. Pide el nombre de la ciudad, no la ubicación. Dice a qué servicio consulta, envía solo coordenadas redondeadas y guarda la última respuesta. El proveedor lo elige la persona antes de escribir el código, después de leer sus condiciones de uso comercial.

**Sistema:** CPU con `GetSystemTimes`, memoria con `GlobalMemoryStatusEx`, red con `GetIfTable2`. La temperatura y la GPU por proceso no tienen una vía simple y estable: no prometerlas.

## 7.3 Vista de reposo

La «vista de bloqueo» que sí se puede hacer bien. **Archivo:** nuevo `src/rest.rs`.

Una ventana a pantalla completa por monitor, con tu hora, tu música y tu fondo. Cuando volvés, desaparece o pide el bloqueo real de Windows.

```text
                    21:47
              Lunes 28 de diciembre

        [portada]  Título de la canción
                   Artista    ⏮ ⏸ ⏭

   Mañana 09:30 …                    82 %
```

| Clave en `[rest]` | Valores | Fábrica |
|---|---|---|
| `idle` | 0 a 60 min; 0 la apaga | 0 |
| `lock` | `never`, `after`, `now` | `after` |
| `grace` | 0 a 60 s antes de bloquear | 5 |
| `background` | `wallpaper`, `color`, `folder`, `scene` | `wallpaper` |
| `blur`, `dim` | 0–1 | 0,3 y 0,35 |
| `blocks` | hora, fecha, música, notas, batería | hora, fecha, música |
| `layout` | `center`, `left`, `corner` | `center` |
| `screens` | todas, principal | todas |

1. Entrada por atajo, por la flor, por esquina activa (8.7) o por inactividad con `GetLastInputInfo`.
2. No entrar sola si hay video o presentación: consultar `SHQueryUserNotificationState`, la pantalla completa ya detectada y una sesión de video sonando.
3. Sale con tecla, clic o más de 12 píxeles de movimiento. Los primeros 400 ms se ignoran.
4. Con `lock = "after"`, al volver llama a `LockWorkStation` si pasó la gracia. Con `now`, bloquea y muestra la vista antes. **Windows dibuja su pantalla y pide la clave; VEIL nunca la toca.**
5. Texto en Ajustes, sin vueltas: «La vista de reposo no protege tu sesión. Para eso, activá el bloqueo.»
6. No impedir que la pantalla se apague. Al apagarse, cerrar la vista.
7. Mover el contenido 8 píxeles cada minuto, para cuidar pantallas OLED. Fondo negro puro en los demás monitores, si se elige.
8. No mostrar títulos de avisos ni notas salvo que se active: la vista la ve cualquiera que pase.
9. Con `scene`, la escena de 6.4 ocupa la pantalla. Aquí no hace falta el escritorio, así que funciona aunque 6.2 falle.

**Prueba.** Unitaria del estado con reloj inventado: inactividad, gracia, video y movimiento chico. En vivo con `lock = "never"`. Con `after`, solo si la persona lo pide: bloquea su sesión.

### Como protector de pantalla

El mismo ejecutable copiado como `VEIL reposo.scr` responde a `/s`, `/p <ventana>` y `/c`. Es el mecanismo de Windows para mostrar algo propio y volver a la pantalla de inicio de sesión al reanudar. VEIL genera el archivo y abre el panel de Windows; la persona lo elige.

## 7.4 Imagen de la pantalla de bloqueo

**Comprobar primero, con permiso de la persona.** `UserProfilePersonalizationSettings::TrySetLockScreenImageAsync`, característica `System_UserProfile`. Sin paquete, `IsSupported` responde que sí, pero no se cambió ninguna imagen: puede devolver `false`. Reserva: `LockScreen::SetImageFileAsync`. Si ninguna sirve, abrir la página de Windows.

1. Elegir una imagen, la misma del escritorio o una compuesta: tu fondo con desenfoque, oscurecido, y una frase o tu lista del día.
2. No dibujar la hora: Windows ya pone la suya encima.
3. Archivo nuevo cada vez, `cache/bloqueo-<fecha>.png`. Con el mismo nombre, Windows puede no actualizarla. Borrar las anteriores.
4. Devuelve si pudo. Una directiva de empresa puede impedirlo: decirlo.
5. Antes, guardar `LockScreen::OriginalImageFile` en `copias/`. «Volver a la anterior».
6. Solo al pulsar «Aplicar». La rotación diaria se activa aparte.
7. Avisar que Contenido destacado de Windows deja de mostrarse.
