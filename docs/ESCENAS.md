# Cómo hacer una escena

Una escena es una página web que se dibuja detrás de los iconos del escritorio. Vive en una carpeta, no necesita ninguna biblioteca y VEIL genera sus controles.

**La forma corta:** Fondos → Escenas → **Crear una**. VEIL copia una plantilla comentada a `escenas/`, abre `index.html` en el Bloc de notas y muestra la escena en una ventana que se recarga cada vez que guardás. En esa ventana, F12 abre las herramientas del navegador.

## Si ya tenés una página

Fondos → Escenas → **Agregar un HTML**. Elegí un archivo `.html` o una carpeta: VEIL la copia, le escribe la ficha y le saca la foto. Sirven los fondos de Lively Wallpaper que son HTML; de su ficha VEIL toma el nombre y qué página abrir.

- De una carpeta se abre `index.html` o, si no está, la única página que haya.
- Empieza siguiendo al ratón. En **Interactivo** lo cambiás: quieto, sigue al ratón, o con clics y rueda.
- Las escenas no tienen internet. Si la página pide un archivo de afuera, VEIL te dice cuál. Bajalo, guardalo en la carpeta de la escena y cambiá en la página la dirección por su nombre:

```html
<script src="https://cdn.ejemplo.com/three.min.js"></script>   <!-- no llega -->
<script src="three.min.js"></script>                            <!-- sí -->
```

## La carpeta

```text
mi-escena/
  escena.toml    ficha
  index.html     la página
  vista.jpg      miniatura de 640 × 360, obligatoria para compartirla
```

Se admiten páginas (`html`, `htm`, `js`, `mjs`, `css`, `json`, `txt`, `md`, `xml`, `csv`), imágenes (`svg`, `png`, `jpg`, `jpeg`, `webp`, `gif`, `avif`, `bmp`, `ico`, `cur`, `hdr`), letras (`woff`, `woff2`, `ttf`, `otf`), video y sonido (`mp4`, `m4v`, `webm`, `ogv`, `mp3`, `m4a`, `ogg`, `wav`) y lo que usan las escenas en 3D (`glsl`, `vert`, `frag`, `wasm`, `bin`, `glb`, `gltf`, `obj`, `mtl`). Hasta 200 MB en total, sin accesos directos ni enlaces a otras carpetas.

## La ficha

```toml
format = 1
id = "mi-escena"          # minúsculas, números y guiones
name = "Mi escena"
author = "Tu nombre"
version = "1.0"
entry = "index.html"      # si falta, es index.html
permissions = ["theme", "mouse"]
fps = 30                  # 15, 30 o 60

[[option]]
id = "fuerza"
label = "Fuerza de la lluvia"
kind = "range"
min = 0
max = 100
step = 1
value = 40
```

| `kind` | Control | Qué lleva |
|---|---|---|
| `range` | Deslizador | `min`, `max`, `step` y `value` |
| `toggle` | Interruptor | `value = true` o `false` |
| `choice` | Botones | `items = [{ value = "fino", label = "Fino" }, …]` y `value` |
| `color` | Campo de color | `value = "#8fb8ff"` |
| `text` | Campo de texto | `value`, hasta 200 letras |
| `image`, `video` | Elegir archivo | `value = ""`. La página recibe una dirección, nunca la ruta |

| Permiso | Qué recibe la página |
|---|---|
| `mouse` | Movimientos del puntero sobre el escritorio, como `pointermove`. La persona puede apagarlos, o pedir que sigan sobre las ventanas |
| `clicks` | Clics izquierdo y derecho, y la rueda, sobre el escritorio vacío. Los enciende la persona en **Interactivo** |
| `theme` | Colores de VEIL y si es claro u oscuro |
| `media` | Lo que suena: título, artista, avance y portada |
| `system` | CPU, memoria y batería |
| `spectrum` | 32 barras con el ritmo del sonido. También lo enciende la persona |

La persona ve la lista antes de encenderla. Pedí solo lo que uses. Cuánto del ratón recibe cada escena lo decide ella, aunque la ficha no lo pida.

Un clic derecho te llega y también abre el menú de Windows: no lo uses para algo importante. Un clic en un icono, en un widget o en una ventana no te llega nunca.

## Lo que recibe la página

VEIL agrega el objeto `veil` antes que tu código:

```js
veil.on('opcion',  o => {})  // { id, value }
veil.on('tema',    t => {})  // { fondo, texto, acento, oscuro }
veil.on('musica',  m => {})  // { titulo, artista, sonando, avance, duracion, portada }
veil.on('sistema', s => {})  // { cpu, memoria, bateria }, cada 2 s
veil.on('ritmo',   r => {})  // { bandas: 32 números de 0 a 1 }, 30 por segundo
veil.on('pausa',   p => {})  // { si }: se detuvo o volvió
veil.quieto                  // la persona pidió menos movimiento
veil.cuadros                 // cuadros por segundo vigentes
veil.idioma                  // idioma de VEIL: 'en' o 'es'
```

Lo último que hubo de cada cosa llega apenas te suscribís: no hace falta pedir nada.

- Usá `requestAnimationFrame`. El tope de cuadros lo pone VEIL y puede bajar con batería.
- Si `veil.quieto` es verdadero, dibujá una vez y volvé a hacerlo solo cuando algo cambie.
- Escribí los títulos de canciones con `textContent`, nunca con `innerHTML`: vienen de otras aplicaciones.
- Un lienzo a pantalla completa cuesta por píxel. En una pantalla grande conviene dibujar con menos resolución.

## Lo que no puede hacer

No hay permiso de red. Todo lo que no esté en tu carpeta se niega: otras páginas, `file://`, ventanas nuevas, descargas, diálogos, portapapeles, pantalla completa, cámara, micrófono y ubicación. Tampoco recibe el teclado, en ningún caso.

La escena corre en `veil-scene.exe`, un proceso aparte con tope de memoria. Si deja de responder 8 segundos o pasa el tope, se cierra. A la tercera vez en un minuto queda apagada y se ve el fondo de Windows. La barra y el dock siguen funcionando.

VEIL la detiene cuando una ventana tapa la pantalla, y la cierra si sigue tapada un minuto, con un juego o video a pantalla completa, con la sesión bloqueada, en una conexión remota o al ahorrar energía. Guardá en `localStorage` lo que quieras conservar.

## Compartirla

Pasá la carpeta. Quien la recibe usa **Agregar un HTML → Una carpeta…**; VEIL la revisa y la copia. Si ya tenía una con el mismo `id`, la anterior va a la Papelera. No hay catálogo en línea.
