# Entrega 4 · Temas, medidas y bordes (0.11)

[Volver al plan](README.md) · Tareas F05, J01, J03, J06, K01, K03, K04

Hoy hay tres acabados, cinco acentos y diez medidas. El color de fondo está fijo en `Theme::with` y el borde es siempre de un píxel. Solo el dock sin cristal tiene una sombra fija, de cinco capas, dibujada dentro de su propia ventana.

## 4.1 Archivo de tema

**Archivos:** nuevo `src/themes.rs`; `src/theme.rs`. Los de fábrica en `assets/temas/*.toml`, incluidos con `include_str!`; los tuyos en `temas/` de la carpeta de datos.

```toml
format = 1
name = "Bosque"
author = "VEIL"

[dark]                    # puede traer [dark], [light] o ambos
background = "#10201a"
text = "#eef5ef"
accent = "#8fd6a8"
alert = "#ff8f87"

[shape]
radius = 22               # dock
panel_radius = 20
border = 1.0
border_color = "edge"     # edge, accent o #rrggbb
border_alpha = 0.26
shadow = 0.35
glass = true
tint = 0.62

[text]
family = "Segoe UI Variable Text"
scale = 1.0
```

1. El resto de los roles (`tile`, `edge`, `muted`, `bar`, `panel`) se sigue derivando con `mix` y `alpha`. Un tema da cuatro colores, no doce: así no hay combinaciones ilegibles.
2. **Validar contraste al cargar.** Sacar `ratio` de la prueba `glass_keeps_text_readable` a una función pública. Texto ≥ 4,5:1 sobre el fondo y, con cristal, sobre una ventana blanca y una negra. Acento ≥ 4,5:1 sobre el panel, porque `button` lo usa como texto.
3. Si no llega, corregir el acento hacia el texto hasta cumplir y avisar «Ajusté el acento para que se lea». No rechazar el tema.
4. Nuevo rol `alert`, para cerrar todo, errores y batería baja.
5. **`Config` sigue guardando todos los valores efectivos**, como hoy, más `theme = "bosque"`. Aplicar un tema copia su `[shape]` y su `[text]` a `Config` si elegís «Aplicar también forma»; los colores se leen del archivo del tema. «Cambiado» es comparar cada valor con el del tema. No guardar solo diferencias: la mayoría de los campos son obligatorios y `save` escribe todo.
6. Compatibilidad: `theme = ""`, valor para archivos existentes, conserva el cálculo actual con `style`, `seed`, `dark` y `wallpaper`. Con tema, `seed` manda sobre el acento solo si se eligió uno a mano: clave `accent_from = "theme"`, `"wallpaper"` o `"manual"`.
7. **Texto sobre `tile` en `t.fg`, no en acento.** `button` escribe hoy en acento sobre el mosaico, y ahí las ocho paletas quedan entre 3,3 y 4,4. Con `t.fg` dan 5,7 o más. El acento queda para el icono, la marca y el borde.

**Paletas de fábrica.** Contraste calculado con el tinte por defecto y el peor caso entre fondo blanco y negro:

| Tema | Fondo | Texto | Acento | Texto | Barra, cristal | Secundario, panel | Acento, panel |
|---|---|---|---|---|---|---|---|
| Noche | `#14161f` | `#f4f5fb` | `#a5c5f5` | 16,6 | 4,6 | 5,3 | 5,7 |
| Grafito | `#17181a` | `#f2f2f0` | `#d6d3cc` | 15,8 | **4,4** | 5,1 | 6,5 |
| Papel (claro) | `#f6f3ec` | `#22201c` | `#7f3812` | 14,7 | 5,6 | **4,3** | 4,9 |
| Bosque | `#10201a` | `#eef5ef` | `#8fd6a8` | 15,2 | **4,3** | 5,0 | 5,5 |
| Brasa | `#211512` | `#fbf1ec` | `#ff9a76` | 16,0 | 4,5 | 5,2 | 4,8 |
| Océano | `#0c1c26` | `#ecf6fa` | `#6fd0e8` | 15,8 | **4,48** | 5,1 | 5,4 |
| Lavanda (claro) | `#f4f2fa` | `#24213a` | `#5b45a8` | 14,0 | 5,3 | **4,2** | **4,2** |
| Neón | `#0d0b14` | `#f5f0ff` | `#e58bff` | 17,5 | 4,9 | 5,8 | 5,1 |

En negrita, lo que no llega a 4,5. Brasa queda justo en el límite. Se corrige con el tinte propio de cada tema: 0,64 en Brasa y Océano, 0,66 en Grafito y Bosque, 0,70 en Papel y Lavanda. Con esos valores las tres columnas de cristal dan 4,6 o más. Recalcular en la prueba, no confiar en esta tabla.

**Galería.** En Apariencia, tarjetas de 160 × 100 con dock, barra y panel en miniatura, pintados por el mismo código a escala. Pasar el puntero muestra; pulsar aplica; Esc vuelve.

**Prueba.** Los ocho cumplen los contrastes. Un tema con texto igual al fondo se corrige o se rechaza con motivo.

## 4.2 Claro, oscuro o según Windows

1. `mode = "dark"`, `"light"`, `"windows"` o `"schedule"` reemplaza a `dark`. Migrar.
2. Windows: valor `AppsUseLightTheme` en `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`, solo lectura, y aviso con `UISettings::ColorValuesChanged`, cuya característica ya está activa.
3. Horario: dos horas a mano. Sin ubicación.
4. Transición: fundir la superficie anterior sobre la nueva en 170 ms. Con `motion = false`, cambio directo.

## 4.3 Bordes y sombra

**Medidas nuevas en `src/knob.rs`:**

| Knob | Clave | Rango | Valor |
|---|---|---|---|
| Grosor del borde | `border` | 0–4, paso 0,5 | 1 |
| Intensidad del borde | `border_alpha` | 0–1 | 0,2 |
| Sombra | `shadow` | 0–1 | 0,35 |
| Redondeo de paneles | `panel_radius` | 0–32 | 20 |
| Redondeo de menús | `menu_radius` | 0–24 | 14 |
| Redondeo de realces | `inner_radius` | 0–20 | 12 |

Más `border_color` (borde, acento o propio) y `border_glow`, un borde interior claro arriba para el acabado Cristal.

1. Todo contorno pasa por `Canvas::stroke`. Buscar los usos de `outline` y los radios escritos a mano: `RADIUS` en `src/panel.rs` y los 12 y 13 de `button` e `icon`.
2. Radios interiores: el exterior menos el relleno, con mínimo 4. Así los rincones quedan paralelos a cualquier valor.
3. En contraste alto, borde de 2 píxeles y color del sistema, sin importar la configuración.
4. **Sombra: cuidado con los clics.** En una ventana por capas, todo píxel con algo de opacidad recibe el ratón. Una sombra dibujada en la ventana del dock robaría clics a la de abajo. Va en una ventana aparte creada con `overlay()`, que deja pasar el ratón, por debajo del cristal.
5. **Vaciar el interior de la silueta.** El cristal desenfoca lo que tiene detrás: una sombra completa lo ensuciaría. Solo se pinta el anillo exterior. Comparar el color del centro del dock con sombra y sin ella: tiene que ser igual.
6. Colocarla en un módulo propio, `src/shade.rs`, que funcione también sin cristal: `glass::place` vuelve de inmediato cuando está apagado. Mover las tres ventanas en un mismo `DeferWindowPos`, o las dos que haya.
7. Quitar la sombra vieja de `paint` en `src/dock.rs`; si no, habría dos.
8. Dibujarla una vez por medida y reutilizarla. No recalcularla durante la animación: solo cambia la opacidad.
9. La silueta curva de la barra no lleva sombra. La flotante, sí.

**Prueba.** Unitaria: con sombra al máximo, `WindowFromPoint` a 6 píxeles del dock devuelve la ventana de abajo. Vista previa con borde 0, 1 y 4, y radio 0 y máximo. Medir el cuadro del dock: no más de 0,3 ms adicionales.

## 4.4 Tamaños de todo

| Knob | Clave | Rango | Valor | Afecta |
|---|---|---|---|---|
| Tamaño del texto | `text_scale` | 0,85–1,5 | 1 | Barra, paneles, menús, vista general |
| Tamaño de paneles | `panel_scale` | 0,85–1,4 | 1 | Factor en `card_layout` |
| Densidad | `density` | compacta, normal, amplia | normal | Alto de fila y aire en `Flow` |
| Radio de ampliación | `spread` | 1–5 | 2,6 | Existe en el archivo, falta el control |
| Indicadores | `dot_size` | 2–8 | 4 | Puntos y líneas bajo los iconos |
| Relleno del dock | `dock_pad` | 4–24 | automático | Hoy es `size · 2/9` |
| Ancho del título | `media_title` | 60–360 | 180 | 1.6 |
| Aire de la barra | `bar_gap` | 0–16 | 8 | Separación entre módulos |
| Tamaño de vista general | `view_scale` | 0,7–1,3 | 1 | Tarjetas y miniaturas |

1. Multiplicar por el tamaño de texto de Windows: `UISettings::TextScaleFactor`, con aviso al cambiar. Cierra la parte pendiente de L04.
2. Escalar **texto** es distinto de escalar el panel: las filas crecen y el contenido se desplaza (2.4). Nada se corta.
3. **Tamaños rápidos** arriba de la sección Dock: Mini 28, Normal 39, Grande 52 y Enorme 68. Ajustan juntos icono, separación, radio y relleno.
4. Bloqueo de proporción: al mover el tamaño, el resto acompaña. Encendido de fábrica.
5. Número editable: doble clic en el valor permite escribirlo.

**Prueba.** Recorrer cada `Knob` en mínimo, valor y máximo con todas las páginas: ningún objetivo pisa a otro ni sale. Texto al 150 % en 1366 × 768.

## 4.5 Dock en los cuatro bordes

`dock_edge = "bottom"`, `"left"`, `"right"` o `"top"`, este último solo sin barra superior en ese monitor.

1. En `src/dock.rs`, `Layout` calcula **a lo largo** y **a través**, no ancho y alto. `hit`, `back`, `rest`, `travel` y `paint` convierten al final con una sola función `to_screen(along, across)`.
2. Los iconos no giran. En vertical, el reloj se apila en dos líneas y los nombres salen hacia el centro de la pantalla.
3. Adaptar el recorrido de entrada, la zona de revelado de `scene`, la posición de `peek.rs` y la de los menús de 3.1.
4. En un borde compartido con otro monitor, exigir 450 ms para revelarlo.
5. `dock_reserve = false`: reservar espacio como la barra, con `appbar.rs`.

**Prueba.** Repetir las unitarias del dock en los cuatro bordes. Las de abajo no cambian ni un píxel.

## 4.6 Compartir y volver atrás

1. «Exportar tema» e «Importar tema» con `IFileSaveDialog` e `IFileOpenDialog`, extensión `.veiltema`, que es el mismo TOML.
2. Al importar: máximo 64 KB, `deny_unknown_fields`, solo las tablas de 4.1. **Se rechazan rutas, anclados, atajos, menús y cualquier comando**, nombrando la línea.
3. Mostrar antes y después, con lista de diferencias. Nada se aplica hasta aceptar.
4. Exportar no incluye anclados, monitores ni nombres de archivo de fondo.

**Prueba.** Importar un tema con `pinned`, otro de 1 MB, otro con color inválido y otro con texto igual al fondo.

## 4.7 Iconos propios

1. `[icons]`: identificador de aplicación → archivo en `iconos/`. Al elegir un PNG, ICO o SVG ya rasterizado se copia ahí a 256 píxeles. No se guarda la ruta original.
2. Nombre propio en `[names]`.
3. Estilos para todo el dock: original, monocromo con el color del texto y placa del color del tema detrás del icono. Aplicarlos en `Cache` al cargar, no en cada cuadro.
4. Sin archivo, vuelve el de Windows y el anclado sigue funcionando.

## 4.8 Perfiles

Un perfil guarda tema, medidas, módulos, posición y comportamiento. No guarda anclados.

| Perfil | Idea |
|---|---|
| **Impulso** | Barra curva, dock mediano con ampliación, escenas permitidas |
| **Cristal** | Barra flotante, bordes claros, sombra, tinte bajo |
| **Concentración** | Barra recta de 20, dock oculto, sin música ni avisos, colores apagados |
| **Táctil** | Iconos de 56, densidad amplia, sin depender del puntero encima |

Guardar el actual con nombre, cambiar desde la flor o con atajo, y deshacer. Al cambiar, mostrar qué se modificó.

## 4.9 Colores desde el fondo

`sample` elige un único color. Devolver los cinco grupos más pesados y distintos entre sí y ofrecerlos como muestras junto a los acentos de fábrica. Reutiliza el mismo conteo; no agrega lecturas del disco.
