# Entrega 3 · Menús y ajustes (0.10)

[Volver al plan](README.md) · Tareas E03, E04, E05, F06, I01, K01

Los menús del dock son `CreatePopupMenu`: grises, sin iconos, con otra letra y otro radio. Y Personalización tiene tres secciones con coordenadas a mano, sin lugar para lo que viene.

## 3.1 Menú propio

**Archivo:** nuevo `src/menu.rs`. Reemplaza el bloque nativo de `Ui::click` en `src/main.rs`.

```rust
pub enum Item {
    Do { id: String, icon: Icon, title: String, hint: String, ready: Ready, danger: bool },
    Check { id: String, title: String, on: bool },
    Pick { id: String, options: Vec<(String, String)>, now: usize }, // segmentos en una fila
    Slide(Knob),
    Sub { icon: Icon, title: String, items: Vec<Item> },
    Head(String),
    Line,
}
pub fn place(anchor: [i32; 4], size: (i32, i32), screen: RECT, side: Side) -> ([i32; 2], Side);
```

**Aspecto.** Mismo cristal y tinte que los paneles (`glass::place`). Fila de 34 unidades, icono en una columna de 34, texto de 13, atajo a la derecha en secundario. Radio exterior 14, relleno 6 y realce con radio 8, para que las curvas sean concéntricas. Ancho según el texto, entre 200 y 360.

**Comportamiento.**

1. Sale del icono pulsado, centrado sobre él y a 8 unidades del dock. Si no entra, `place` lo corre o lo pone del otro lado. Nunca cruza a otro monitor.
2. Ventana propia de `window("Menú", true, true)`, con el teclado mientras está abierta. Se cierra con Esc, al perder el foco o al pulsar afuera, y devuelve el foco a la ventana de origen, como `dismiss`.
3. ↑ ↓ recorren, → y Enter abren submenú, ← vuelve, Inicio y Fin van a los extremos. Escribir una letra salta a la fila que empieza así.
4. Submenú a los 180 ms. Mientras el puntero va hacia él en diagonal no se cambia de fila: comprobar si está dentro del triángulo entre el punto de salida y los dos bordes cercanos del submenú.
5. Pulsar, arrastrar y soltar sobre una fila también la ejecuta.
6. Entrada con `Presence`, 6 unidades de recorrido desde el lado del ancla. Los submenús, sin recorrido.
7. Más alto que la pantalla: se desplaza con flechas en los extremos.
8. **F6 sigue abriendo el nativo.** Es la vía para lectores de pantalla hasta terminar 9.5.
9. No es un bucle modal: los avisos y el resto de VEIL siguen vivos. Si la aplicación del menú se cierra, el menú también.

**Prueba.** Unitarias de `place` en las cuatro esquinas, con monitor de X negativa y menú más alto que el área. Unitaria del triángulo. En vista previa, los menús de 3.2 en claro, oscuro y contraste alto.

## 3.2 Qué lleva cada menú

Una fila existe solo si su acción está en el catálogo. Lo marcado con un número llega en ese punto y **no se dibuja antes**, ni siquiera apagado.

| Dónde | Contenido, en orden |
|---|---|
| **Aplicación del dock** | Ventanas abiertas con × para cerrar · Recientes (3.3) · Nueva ventana · Abrir como administrador · Mostrar en carpeta · Mover ventanas a → monitor · Fijar o quitar · Icono y nombre… → 4.7 · Cerrar todas, en alerta |
| **Fondo del dock** | Tamaño e iconos, con deslizador en el menú · Posición → 4.5 · Ocultar si lo tapan · Separador y carpeta → 8.7 · Perfil → 4.8 · Personalizar dock |
| **Flor** | Buscar · Lanzador → 5.5 · Perfil → 4.8 · Tema → 4.1 · Tareas de Windows → · Bloquear · Reposo → 7.3 · Suspender, reiniciar, apagar → · Ajustes · Salir |
| **Fondo de la barra** | Alto · Forma: curva, flotante, recta · Módulos → con marca · Editar barra · Personalizar |
| **Música** | Abrir reproductor · Elegir reproductor → · Volumen · No mostrar *aplicación* · Mostrar: automático, siempre, nunca |
| **Sonido** | Volumen · Mezclador → 8.2 · Salida en Windows |
| **Reloj** | Segundos · Formato 12 o 24 h · Fecha · Segunda zona horaria → |
| **Widget**, desde 7.1 | Tamaño: chico, mediano, grande · Opciones propias · Duplicar · Bloquear posición · Quitar |

Apagar, reiniciar y cerrar todas piden confirmación en el mismo menú: la fila cambia a «¿Cerrar 4 ventanas? Sí · No» durante 4 s. Se va el `MessageBoxW`.

Las miniaturas siguen en `peek.rs`. No está comprobado que las de DWM se dibujen en una ventana por capas como la del menú; las dos que hoy las usan no lo son.

## 3.3 Recientes de cada aplicación

**Documentado; lectura comprobada.** `IApplicationDocumentLists` con `SetAppID` y `ADLT_RECENT` o `ADLT_FREQUENT` devolvió 10 elementos para el Explorador.

1. Identificador: el AUMID del acceso directo si lo tiene; para apps empaquetadas, el que ya guarda `Entry::key`.
2. Leer en un hilo al abrir el menú, máximo 8. Si tarda más de 150 ms, el menú ya está abierto y la sección aparece sin mover la fila que está bajo el puntero: reservar el lugar solo si la última vez hubo recientes.
3. Abrir con `shell::launch`. Descartar rutas de red que no respondan, siempre fuera del hilo de ventanas.
4. Clave `recent_files = true`. Respetar además la preferencia de Windows que desactiva los recientes en Inicio.
5. **Límite.** Las tareas propias de cada aplicación, como «Nueva ventana privada», no tienen lectura pública. Para eso queda «Menú de Windows», que ya existe por la bandeja.

## 3.4 Personalización nueva

**Archivo:** `src/panel/settings.rs`. Ventana de 760 × 560 lógicas, reducida al área útil. Lista de secciones de 184 a la izquierda y contenido con desplazamiento a la derecha.

Crear en esta entrega Dock, Barra, Menús, Música, Buscador, Atajos, Pantallas, Apariencia y Avanzado, con lo que ya existe. Las otras aparecen con su entrega.

| Sección | Reúne |
|---|---|
| Inicio | Perfil activo, tema, tres ajustes más usados, estado de la barra de Windows |
| Apariencia | Tema, claro u oscuro, acento, cristal, bordes, sombra, texto |
| Dock | Medidas, posición, comportamiento, indicadores, carpetas |
| Barra | Forma, medidas, editor de módulos (3.6) |
| Menús | 3.5 |
| Música | Cuándo mostrar, qué aplicaciones ignorar |
| Buscador | Fuentes, prefijos, historial de uso |
| Fondo | Gestor y escenas |
| Escritorio | Widgets |
| Reposo | Vista de reposo e imagen de bloqueo |
| Atajos | 2.6 |
| Pantallas | Qué va en cada monitor |
| Avanzado | Copias, diagnóstico, abrir el archivo, restaurar |

1. **Buscador de ajustes** arriba de la lista. Filtra por el catálogo y al elegir salta a la fila y la marca 1 s. Escribir en cualquier momento lo activa.
2. **Se ve al instante.** Se conserva la técnica de `slide` y `end_slide`: aplicar al arrastrar, guardar al soltar, Esc cancela.
3. **Deshacer.** Pila de 20 `Config` en memoria. `Ctrl + Z`, `Ctrl + Y` y un aviso de 6 s con «Deshacer» tras restablecer, cambiar de tema o de perfil.
4. **Marca de cambiado.** Un punto junto a cada ajuste distinto del valor de fábrica; pulsarlo vuelve a ese valor. Desde 4.1, la referencia es el tema elegido.
5. Un ajuste apagado por otro explica por qué en la misma fila. Ejemplo ya existente: transparencia de Windows apagada.
6. Cada sección termina en «Restablecer esta sección».
7. El dock y la barra permanecen visibles mientras se edita, como hoy.

**Prueba.** Cada `Knob` y cada `Toggle` del catálogo aparece en alguna sección: recorrerlos y buscar su objetivo. Deshacer veinte cambios vuelve al inicio exacto.

## 3.5 Configurar los propios menús

Lo que pediste como configuraciones especiales. Todo menú termina en «Personalizar este menú…».

```toml
[menus]
density = "normal"        # compact, normal, wide → filas de 28, 34 y 42
icons = true
shortcuts = true
delay = 180               # ms para abrir un submenú, 0–600
radius = -1               # -1 sigue al tema

[menus.dock]              # también: dock_back, flower, bar_back, media, sound, clock, widget
hide = ["app.administrador"]
order = ["app.nueva", "app.carpeta"]

[[menus.custom]]
menu = "flower"
title = "Trabajo"
action = "espacio.trabajo"
```

1. Editor en Personalización → Menús: a la izquierda el menú tal como se ve, a la derecha interruptor y asa para reordenar. Con teclado, Alt + ↑ ↓.
2. `order` nombra lo que va primero; el resto conserva el orden de fábrica. Así, una acción nueva en otra versión aparece sola.
3. Un identificador desconocido se ignora y se conserva en el archivo.
4. No se pueden ocultar «Personalizar», «Ajustes» ni «Salir» en todos los menús a la vez. Siempre queda una salida.
5. `menus.custom` solo admite identificadores del catálogo o rutas a `.exe` y `.lnk`. **Nunca comandos con argumentos.** Los temas importados no pueden traer esta tabla.

**Prueba.** Ocultar todo lo ocultable: siguen Personalizar y Salir. Reordenar, reiniciar y comprobar. Un identificador inventado no impide abrir.

## 3.6 Barra por módulos

**Archivo:** `src/bar.rs`. Hoy el orden y el contenido están escritos dentro de `paint`.

```toml
bar_left = ["inicio", "buscar", "sistema", "titulo"]
bar_center = ["musica", "ventanas", "reloj"]
bar_right = ["idioma", "red", "sonido", "bateria", "bandeja", "ajustes"]
```

```rust
trait Module {
    fn want(&self, s: &State, b: &Canvas, m: &Metrics) -> Want; // ideal, mínimo o nada
    fn paint(&self, p: &mut Painter, x: i32, w: i32);
    fn rank(&self) -> u8;                                       // quién cede primero
}
```

1. Tres pasos: pedir medidas, repartir y dibujar. El reparto es una función pura: izquierda y derecha desde los extremos, el centro sobre el eje de la pantalla.
2. Si falta lugar, primero pasar de ideal a mínimo por `rank`, después quitar. Orden de salida: título, idioma, música, fecha, batería. **Ajustes y reloj nunca se quitan.**
3. Módulos nuevos: segunda hora, CPU y memoria, batería de auriculares si Windows la informa, separador, espacio y texto fijo.
4. Por módulo: `auto` o `always`, icono, texto o ambos.
5. **Modo edición.** Desde el menú de la barra: los módulos se despegan, se arrastran entre zonas con hueco animado y aparece una bandeja con los disponibles. Esc cancela todo, Enter guarda.
6. Por monitor: `[[screens]]` con el identificador estable del monitor y sus propias listas. Al desconectarlo se conserva.
7. **Clic por módulo:** izquierdo, derecho, central y rueda se eligen del catálogo. De fábrica, los de hoy.

**Prueba.** Ampliar `controls_never_overlap`: treinta órdenes al azar con semilla fija, por los cinco anchos y tres alturas. El centro queda en el eje ± 1 píxel. A 640 siguen Ajustes y reloj.

## 3.7 Terminación

- Fondo de realce que entra en 90 ms, como el que ya tiene la barra, en paneles y menús. Al pulsar, un tono más, sin mover el texto.
- Superficie mínima para tocar: 32 unidades de alto; 44 con `touch`.
- Números alineados: medir el ancho del «0» y reservarlo en porcentajes y tiempos para que no tiemblen.
- Tooltips en todo botón con icono solo, con su atajo.
- Estados vacíos con una acción. «No hay redes. Encender Wi-Fi», no una lista en blanco.
- Vista general, miniaturas y ayudas son opacas desde la 0.7. Llevarlas al cristal en esta entrega, con el tinte de los paneles. La vista general no es una ventana por capas: comprobar primero que las miniaturas de DWM queden por encima del cristal.
