# Entrega 2 · Cimientos (0.9)

[Volver al plan](README.md) · Tareas A02, A05, A06, B01, B02, K02, L05

Casi no se ve, pero sin esto las entregas 3 a 9 se pisan entre sí. `main.rs` pasa de 2300 líneas, los paneles tienen coordenadas escritas a mano, hay un solo atajo global y la configuración vive junto al ejecutable, así que actualizar o mover VEIL la pone en riesgo.

**Regla de la entrega:** comportamiento idéntico, salvo donde se indica. Comparar las capturas de `--preview` antes y después de cada punto.

## 2.0 Medir siempre igual

Va primero: los puntos siguientes comparan contra estos números. **Archivo:** nuevo `src/measure.rs`, `veil --medir 60 --aislado <carpeta>`.

Informa CPU total, memoria privada, objetos GDI y USER con `GetGuiResources`, repintados por superficie y cuadros perdidos. Termina en un minuto y escribe `medicion.toml`.

| Límite para la 1.0 | Valor |
|---|---|
| CPU en reposo, todo el equipo | < 0,3 % |
| Memoria privada sin escenas | < 80 MB |
| Cuadro del dock en movimiento, p95 | < 8 ms |
| Abrir un panel o el buscador, p95 | < 80 ms hasta el primer cuadro |
| Objetos GDI tras 100 aperturas | Vuelven al inicial ± 5 |

Son objetivos, no mediciones. La primera tarea es escribir al lado los valores de la 0.8.

## 2.1 Carpeta de datos

**Archivos:** `src/paths.rs`, `src/theme.rs`, `src/main.rs`, `src/taskbar.rs`, `Restaurar barra.cmd`.

Orden de elección en `paths::root()`:

1. `--aislado <carpeta>`.
2. Modo portátil: la carpeta que hoy calcula `main()`, si ahí ya existe `config.toml` o un archivo vacío `portable.txt`. Es la del ejecutable, o la raíz del proyecto cuando el ejecutable está en `target\release`. **Mantener ese salto:** ahí viven tu configuración y el estado de la barra.
3. `%LOCALAPPDATA%\VEIL`.

| Hoy | Pasa a |
|---|---|
| `config.toml` | `paths::root()/config.toml` |
| `veil.local.toml` | `config.nuevo.toml`, renombrado al terminar |
| `veil.taskbar.state` | misma raíz, nunca dentro de `cache/` |
| — | `temas/`, `escenas/`, `iconos/`, `cache/`, `copias/`, `uso.toml`, `veil.log` |

1. Dejar de depender de la carpeta de trabajo: rutas absolutas en los cinco usos de `"config.toml"` (tres en `main.rs`, dos en `theme.rs`), en `veil.local.toml` y en `STATE`.
2. El proceso auxiliar tiene que ver el mismo estado: `Guard::start` le pasa `--datos <carpeta>`.
3. `Restaurar barra.cmd` llama al ejecutable, y es él quien resuelve la carpeta. Si encuentra un estado antiguo junto al ejecutable, también lo restaura.
4. Los ejecutables van a otra carpeta, `%LOCALAPPDATA%\Programs\VEIL` (9.3). Así actualizar o quitar VEIL no toca tus datos.

**Prueba.** Unitarias del orden con carpetas temporales. En vivo aislado: la carpeta del proyecto queda sin archivos nuevos.

## 2.2 Configuración que no se rompe

**Archivo:** `src/theme.rs`; conviene separar `Config` en `src/config.rs`.

1. Clave `version = 2`. Si falta, es la 1.
2. Leer a `toml::Table`, aplicar `migrate(table, desde)` paso a paso y recién entonces convertir. Las migraciones son funciones puras con prueba propia.
3. Antes de migrar, copiar a `copias/config-v1-AAAAMMDD.toml`. Conservar las cinco últimas.
4. Mantener `deny_unknown_fields`: detecta errores de tipeo. Para el mensaje usar `toml::de::Error::span()` y mostrar línea, campo y valor admitido.
5. `Config::save` escribe hoy sin validar. Convertir a texto, pasarlo por `Config::parse` y recién entonces reemplazar. Antes de reemplazar, copiar el archivo vigente, si es válido, a `copias/ultima-valida.toml`.
6. Hoy un archivo inválido al iniciar cierra VEIL con un aviso. Pasa a cargar `ultima-valida.toml`, marcar la flor y ofrecer «Ver el error», «Volver a la última válida» y «Empezar de nuevo».
7. Escritura: archivo temporal en la misma carpeta, `sync_all` y renombrar.
8. Un número fuera de rango se acota y se avisa. Una estructura inválida se rechaza.

**Prueba.** Migrar las plantillas de 0.2 a 0.5, que están en Git (`git show <commit>:config.example.toml`), y la de 0.7 del árbol actual. Cortar el archivo por la mitad: VEIL abre con la copia.

## 2.3 Catálogo de acciones

Hoy la misma acción se escribe en el buscador, en el menú F6, en los paneles y en `show_hint`, con textos distintos.

**Archivo:** nuevo `src/catalog.rs`.

```rust
pub struct Item {
    pub id: &'static str,            // "dock.crecer", estable: se guarda en la configuración
    pub title: &'static str,
    pub words: &'static str,         // sinónimos para el buscador
    pub icon: &'static str,
    pub group: Group,                // Ventana, Dock, Barra, Música, Sistema, Apariencia, VEIL
    pub action: Action,
    pub ready: fn(&Context) -> Ready, // Yes, No("motivo"), Hidden
}
```

1. Mover las 37 acciones de `rebuild` en `src/search.rs` y las 20 de `system::LINKS`.
2. `Action::Set(&'static str)` tiene claves sueltas. Reemplazarlas por `enum Toggle` con `get(&Config)`, `flip(&mut Config)` y `label()`, al estilo de `Knob`. El compilador detecta la que falte.
3. Buscador, F6, `show_hint`, atajos y menús leen de aquí. Con `No(motivo)` se muestra apagada y explica.
4. Es la lista que ven la ayuda de atajos (2.6) y la edición de menús (3.5).

**Prueba.** Identificadores únicos, títulos no vacíos, cada `Toggle` y cada `Knob` presente. Buscar «blur», «vidrio» y «desenfoque» encuentra lo mismo.

## 2.4 Paneles que se acomodan solos

**Archivos:** `src/panel.rs` se divide en `src/panel/{mod,settings,controls,calendar,network,tray,media}.rs`.

```rust
pub struct Flow { x: i32, y: i32, w: i32, gap: i32 }
impl Flow {
    fn row(&mut self, h: i32) -> [i32; 4];
    fn split(&mut self, h: i32, parts: &[f32]) -> Vec<[i32; 4]>;
    fn grid(&mut self, cols: i32, h: i32, n: usize) -> Vec<[i32; 4]>;
    fn title(&mut self, ui: &mut Painter, text: &str);
}
```

1. Desplazamiento vertical en `Panel`: `scroll`, alto total del contenido, rueda, Re Pág y Av Pág. Hoy cada página pagina a su manera con `Action::Scroll`.
2. Recorte: `Canvas::clip([i32; 4])` y `unclip()` con `GdipSetClipRectI` y `GdipResetClip`. `hits` conserva **todos** los objetivos, también los ocultos, porque Tab y F6 lo recorren. Es `Panel::hit` quien ignora los que quedan fuera de la zona visible.
3. Al enfocar con Tab algo oculto, desplazar hasta mostrarlo antes de pintar.
4. Indicador de 4 unidades a la derecha, visible solo al mover o al pasar el puntero.
5. Migrar primero Calendario, que es la más simple, y Personalización al final.

**Prueba.** La vista previa ya exige que ningún objetivo salga del panel; sumar que ninguno pise a otro y que cada página entre en 1366 × 768 al 150 %.

## 2.5 Lo que falta en el lienzo

**Archivo:** `src/draw.rs`.

| Función | Para | Cómo |
|---|---|---|
| `stroke(area, r, ancho, color)` | Bordes de 4.3 | Generalizar `outline`; el trazo va por dentro: medio ancho de margen |
| `gradient(area, r, a, b, ángulo)` | Temas | `GdipCreateLineBrushFromRectI` |
| `shadow(area, r, desenfoque, alfa)` | 4.3 | Calcular una vez como nueve piezas y guardarla por medida |
| `paragraph(texto, area, líneas)` | Notas y avisos | Quitar el indicador de una sola línea en `string` |
| `clip`, `unclip` | 2.4 | Ver arriba |

Cada una con prueba de píxeles a escalas 1, 1,25 y 1,5, como las que ya tiene el archivo. No cambiar a Direct2D en esta entrega: el dock tarda 1,85 ms por cuadro y no es el problema.

## 2.6 Varios atajos

**Archivo:** `src/hotkey.rs`.

1. `Bindings`: lista de `Binding`, cada una con dos identificadores alternos. Hoy usa 1 y 2; la número *i* usa `2i + 1` y `2i + 2`. Conservar la técnica actual: registrar el nuevo antes de soltar el viejo.
2. Clave `[hotkeys]`: tabla de identificador de acción a combinación. `overview_hotkey` se migra a `"vista.general"`.
3. `parse` acepta además F1 a F24, flechas y signos, siempre con Ctrl o Alt. La prueba `bindings` exige hoy rechazar `Alt+F12`: actualizarla. **Seguir rechazando la tecla Windows:** está reservada para el sistema.
4. Sección Atajos: pulsar «Grabar», leer la combinación y detectar conflictos internos y con otras aplicaciones, sin perder la anterior.
5. Ayuda con `Ctrl + Alt + /`: superficie con los atajos vigentes, generada del catálogo.
6. **En la copia aislada, vaciar toda la tabla `[hotkeys]`** en `Config::load`, como hace 1.0 con el atajo actual. Si no, la copia de prueba registra atajos reales.

**Prueba.** Dos acciones con la misma combinación: la segunda se rechaza. Un conflicto externo conserva la anterior. Quitar y volver a poner un atajo.

## 2.7 Avisos de Windows en lugar de preguntar

Hoy se consulta el estado cada 65 y 500 ms.

1. `SetWinEventHook` fuera de contexto para `EVENT_SYSTEM_FOREGROUND`, `EVENT_OBJECT_LOCATIONCHANGE` en ventanas principales, mostrar, ocultar y cambio de nombre. Solo publican un mensaje; el trabajo se agrupa cada 50 ms.
2. `WTSRegisterSessionNotification` para bloqueo y desbloqueo. `WM_POWERBROADCAST`, `WM_DISPLAYCHANGE` y `TaskbarCreated` para suspensión, pantallas y reinicio de Explorer.
3. **Antes de frenar los temporizadores, sacar de ellos lo que hoy hacen de paso:**
   - Resultados de `Sampler`, redes y bandeja: cada hilo avisa con `PostMessageW` al terminar.
   - Ayudas (`show_hint`): temporizador de una vez a los 320 ms de entrar.
   - `Dodge::step` necesita una segunda llamada: si queda `since` pendiente, programar una por el tiempo que falta (220, 100 o 450 ms).
   - Segundos del reloj: temporizador alineado al segundo, solo si se muestran.
4. Recién entonces pasarlos a 500 ms y 2 s como red de seguridad. El seguimiento rápido del borde queda solo con el dock oculto.
5. Al bloquear la sesión o apagarse la pantalla: detener todo.
6. Tras `TaskbarCreated`: repetir registros, reserva y anclados sin duplicar nada.

**Prueba.** Treinta cambios de ventana: tiempo hasta el indicador en p50 y p95, antes y después. El dock se sigue ocultando a los 220 ms y la ayuda aparece a los 320. Reiniciar Explorer solo con permiso de la persona.

## 2.8 Fallos que se pueden entender

1. `std::panic::set_hook` escribe versión, archivo, línea y mensaje en `veil.log`, con tope de 256 KB. Sin títulos, rutas ni nombres de red.
2. Tras un fallo, el auxiliar devuelve la barra de Windows. Ya ocurre: agregar la prueba.
3. Reabrir es tarea de VEIL: Windows solo reinicia aplicaciones que llevaban más de 60 s abiertas, y un `panic` de Rust termina el proceso sin que lo considere un fallo. El `panic` del hilo de ventanas abre `veil.exe --tras-fallo` y termina; la copia nueva espera hasta 3 s a que se libere el mutex.
4. `arranques.toml` guarda la hora de los últimos fallos. Dos en un minuto: modo seguro, con tema por defecto y sin escenas, widgets ni reemplazo de la barra. Tres: no reabrir.
5. Sumar `RegisterApplicationRestart` para accesos inválidos de memoria, que no pasan por `panic`.
6. «Copiar diagnóstico» en Avanzado arma un texto con versión, build, monitores, escalas y opciones, sin datos personales, y lo muestra antes de copiarlo.

## Medición inicial 0.8 · 28 de diciembre de 2026

Compilación de depuración en modo aislado durante 60 s. CPU del proceso 1,00 s (0,139 % del equipo), 25 063 424 bytes privados, GDI 55 → 55 y USER 23 → 20. Dock en reposo p95 3,62 ms (16 muestras), barra 2,71 ms (17). Sin aperturas en esa corrida. Quedan por medir 100 aperturas y movimiento sostenido.
