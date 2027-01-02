# 1.3.1 y 1.4 · Lo que pidieron quienes ya lo usan

[Volver al plan](README.md) · [Recorrido](../ROADMAP.md)

Escrito el 1 de enero de 2027 sobre la 1.3.0, con lo que contó Danro después de usarla y de instalarla en dos equipos más. **La etapa 1 salió con la 1.3.1. Las otras cinco están programadas y probadas en un escritorio oculto; lo que falta ver con cuentas y equipos de verdad está [al final](#qué-falta-probar).**

Cada causa dice cuánto se sabe de ella:

- **Comprobado:** se vio pasar o se midió.
- **Leído:** está en el código, pero no se vio en el equipo donde falla.
- **Supuesto:** encaja con lo que cuentan y falta probarlo.

## Orden

| Etapa | Versión | Qué se nota |
|---|---|---|
| [1. Arreglos](#1-arreglos-131) | 1.3.1 | La barra de Windows se oculta de verdad, el dock llega al borde, VEIL abre apenas entra Windows y las zonas horarias se buscan |
| [2. Servicios y modelos](#2-servicios-y-modelos) | 1.4 | OpenRouter con modelos gratis, NVIDIA y un selector de modelos |
| [3. El chat](#3-el-chat) | 1.4 | Respuestas con tablas y código, editar, reintentar y conversaciones guardadas |
| [4. La mascota](#4-la-mascota) | 1.4 | Un personaje animado en la barra y en el panel |
| [5. Fondos HTML interactivos](#5-fondos-html-interactivos) | 1.4 | Un HTML suelto entra con un clic y sigue al ratón |
| [6. Modelos de voz](#6-modelos-de-voz) | 1.4 | Elegir cuánto pesa el que entiende y el que habla |

La 1 va sola y primero: es lo que hoy falla en equipos ajenos. Las demás no dependen entre sí, salvo la mascota, que se luce en el panel que deja lista la 3.

---

## 1. Arreglos (1.3.1)

### 1.1 La barra de Windows no se oculta · hecho

**Leído.** Hay dos caminos que terminan igual, con la barra a la vista:

1. **Nadie lo pidió.** VEIL no toca la barra hasta que se elige en el tercer paso de la bienvenida, y ahí viene marcado dejarla. Quien saltea la bienvenida se queda con las dos barras y nada se lo vuelve a ofrecer.
2. **El auxiliar se rindió una vez.** `taskbar::run` termina con cualquiera de estas cosas, y `Ui::restore_windows` **guarda `replace_taskbar = false`**. El único aviso es un renglón dentro del panel, que casi nadie tiene abierto en ese momento.

| Qué lo hace rendirse | Por qué puede pasar |
|---|---|
| La barra todavía no existe o no se ve | Explorer está arrancando, o se reinició |
| `Ctrl+Alt+Mayús+T` ya es de otro programa | Se pide antes de ocultar nada y, sin el atajo, no sigue |
| Quedó un `veil.taskbar.state` anterior | Se crea con `create_new`, que falla si el archivo existe |
| La barra vuelve a aparecer 60 vueltas seguidas | Son unos diez segundos; otro programa o un aviso pueden mostrarla |

**Qué hacer:**

- Separar lo que la persona **quiere** de lo que **se pudo**. Una falla no cambia la configuración. Solo la cambian la persona y el atajo de recuperación.
- Esperar a que la barra exista y se vea, en vez de terminar. Reintentar a los 2, 10 y 60 segundos, y cada vez que llega `TaskbarCreated`.
- Sin el atajo libre, ocultarla igual y decir que se recupera desde el logo. Probar antes con otra combinación.
- Si no hay caso, avisar en la isla con el motivo y un botón para reintentar.
- En la bienvenida, poner primero «Usar VEIL en lugar de la barra» y marcarlo como recomendado, sin elegirlo por la persona. Quien saltea ese paso recibe la pregunta una vez, en una tarjeta.

### 1.2 Queda un espacio debajo del dock · hecho

Son dos espacios distintos y hay que saber cuál se ve:

- **Leído: uno es a propósito.** `margin = 10` deja el dock a 10 píxeles del borde, multiplicados por la escala.
- **Supuesto: el otro es el lugar de la barra de Windows.** El dock se apoya en el área útil (`Ui::layout`, con `room.bottom`). VEIL oculta la barra y pide que se oculte sola, pero no comprueba que Windows haya devuelto el lugar. Si no lo devuelve, queda una franja vacía del alto de la barra, 48 píxeles al 100 %. En el equipo de Danro el área útil sí llega hasta abajo.

**Qué hacer:**

- Con la barra oculta por VEIL, comprobar que el área útil llegue al borde. Si no llega, volver a pedirlo y, mientras tanto, apoyar el dock en el borde de la pantalla y no en el área útil. Respetar las reservas de otros programas, que no son de Explorer.
- Agregar «Pegado al borde» junto a las medidas rápidas del dock.

### 1.3 Tarda en abrir con Windows · hecho, falta un reinicio de verdad

**Comprobado**, en el arranque del 1 de enero de 2027:

| Hora | Qué pasó |
|---|---|
| 8:09:32 | Abre un programa que usa una tarea programada |
| 8:09:36 | Abre Explorer |
| 8:10:12 a 8:11:29 | Windows abre, de a uno, los programas anotados en el registro |
| Desde las 8:11:40 | Abren los de la carpeta de Inicio |
| **8:12:16** | **Abre VEIL**, 2 minutos y 40 segundos después de Explorer |
| 8:12:21 | Recién ahí empieza a ocultar la barra de Windows |

VEIL se anota con un acceso directo en la carpeta de Inicio (`setup.rs`), que Windows atiende después de todo lo anotado en el registro. Cuantos más programas haya, más tarda. Ese día Danro también lo abrió a mano, así que no se sabe cuál de los dos abrió primero; la espera hasta las 8:11:40 es la misma.

**Qué hacer:**

- Abrir con una **tarea programada al entrar**, de la propia persona, sin permisos de administrador, prioridad 4, sin límite de tiempo y también con batería. Si Windows no deja crearla, queda el acceso directo.
- Al actualizar, cambiar el acceso directo por la tarea solo si estaba encendido. Si la persona lo apagó en el Administrador de tareas, respetarlo. Quitar VEIL borra la tarea.
- Abrir antes que Explorer obliga a terminar 1.1 primero: hoy, sin la barra a la vista, el auxiliar se rinde.
- Mostrar primero la barra y el dock, y dejar para después el clima, los calendarios, los fondos y la comprobación de Windows. Medir desde que abre el proceso hasta el primer cuadro y anotarlo en el diagnóstico.

**Por comprobar:** que una cuenta sin administrador pueda crear la tarea. Necesita permiso para hacerlo en el equipo de Danro. Windows ya dio por válida la tarea sin guardarla.

**Qué lo demoraba por dentro:** medido paso por paso, ni el clima ni los calendarios pesan (menos de 100 milésimas entre todos). Lo que esperaba el dock eran sus iconos, leídos de a uno. Ahora se leen de a cuatro mientras arranca lo demás, y si alguno demora más de 400 milésimas el dock aparece igual y ese icono llega después. Del programa al dock a la vista, en el escritorio oculto y con cinco aperturas intercaladas de cada uno: **de 1,6 a 1,0 segundos**.

### 1.4 Buscar la zona horaria · hecho

**Leído.** En Personalización la lista ya se filtra con el campo de arriba, pero no se nota. En el menú del reloj es una lista larga, sin dónde escribir.

- El menú abre la misma página, con el campo de buscar enfocado y un texto que diga qué se puede escribir.
- Encontrar por país, ciudad o diferencia: «Colombia», «Madrid», «+2». Windows solo nombra algunas ciudades; las demás salen de ICU, que el calendario ya usa en `agenda/zone.rs`.
- Al lado de cada zona, la hora que es ahí. Lo mismo para el widget de reloj.

### 1.5 Un diagnóstico que sirva a distancia · hecho

«Copiar diagnóstico» no cuenta nada de esto. Sumar: por qué se rindió el auxiliar y cuándo, cuántas barras hay y si se ven, el área útil y el borde de cada pantalla, cómo abre con Windows y cuánto tardó. Sin nombres de archivos ni datos de la persona.

### 1.6 Los clics de la barra · hecho, falta sacar un pendrive de verdad

Pedido el 1 de enero, antes de publicar.

- **Volumen:** un clic abre Controles y otro los cierra. Ya no silencia. Silenciar queda en el clic derecho, en Controles y como acción para quien la elija.
- **Batería:** un clic abre su propio menú, el del clic derecho, sin la fila que llevaba a Controles.
- **Expulsar:** una página propia, `drives.rs`, con un botón por dispositivo. Reemplaza la ventana de Windows. Nombra los programas que lo usan con el evento 225 de Kernel‑PnP, que es donde Windows lo anota.

Probado con dispositivos inventados y leyendo los discos de un equipo. Falta sacar de verdad un pendrive, un disco y una tarjeta, y probar con un archivo abierto.

### 1.7 Personalización como una ventana · hecho, falta usarla en una pantalla de verdad

Pedido el 1 de enero, antes de publicar. Personalización y Fondos eran un panel fijo. Ahora son una ventana de Windows que se mueve, se estira, se minimiza y se amplía, figura en el dock y en la barra de Windows, y recuerda su lugar. Cómo está hecha: [decisión 030](../ARCHITECTURE.md#decisión-030--una-ventana-de-verdad-dibujada-por-veil).

Probado en un escritorio oculto. Falta verlo en una pantalla: la sombra, las esquinas redondeadas, acomodarla contra un costado y el menú del clic derecho en el título.

### 1.8 Actualizarse solo · hecho, falta una versión posterior que lo use

Pedido el 1 de enero, antes de publicar: «quiero que el update sea automático, y que se pueda desactivar en configuración». Cómo está hecho: [decisión 031](../ARCHITECTURE.md#decisión-031--actualizarse-solo-sin-servidor-propio-y-con-vuelta-atrás).

Quien tiene la 1.3.0 instala la 1.3.1 a mano. El primer salto automático de verdad es el de la 1.3.1 a la siguiente: hasta que salga, solo se pudo probar con un servidor y carpetas de prueba.

### Se da por terminada

- ✔ Con la barra de prueba (`VEIL_BARRA_DE_PRUEBA`): cada motivo de la tabla de 1.1, sin que cambie la configuración (`hiding_it_never_gives_up_for_good`). El área útil que no se libera se comprueba con medidas inventadas, no con una barra.
- Un reinicio de verdad en el equipo de Danro, con las horas antes y después.
- Los otros dos equipos, con la 1.3.1 instalada por sus dueños y el diagnóstico si algo sigue mal.

---

## 2. Servicios y modelos

### 2.1 OpenRouter

**Comprobado** contra su lista pública el 1 de enero de 2027: 489 modelos, 14 gratis, 12 de ellos pueden usar herramientas.

- **Entrar sin copiar una clave.** «Continuar con OpenRouter» abre el navegador en `https://openrouter.ai/auth` con PKCE y vuelve a una dirección local, como ya se hace con ChatGPT. El código se cambia por una clave en `POST /api/v1/auth/keys` y queda en el Administrador de credenciales. Pegar una clave propia sigue siendo posible. [Documentación](https://openrouter.ai/docs/use-cases/oauth-pkce).
- **Gratis de verdad:** 20 pedidos por minuto y 50 por día; 1000 por día para quien haya comprado al menos 10 créditos. Decirlo en la página, y cuando se acaban. [Límites](https://openrouter.ai/docs/api-reference/limits).
- De fábrica se elige `openrouter/free`, que reparte entre los modelos gratis. [Documentación](https://openrouter.ai/docs/guides/routing/routers/free-models-router).
- Su búsqueda en internet se cobra. Con un modelo gratis se sigue buscando en Wikipedia.

### 2.2 NVIDIA

La dirección es `https://integrate.api.nvidia.com/v1` y habla como OpenAI. La clave se crea en [build.nvidia.com](https://build.nvidia.com). No se encontró una forma de entrar desde otra aplicación, así que se pega la clave. Su lista pública tiene 33 modelos y solo 2 dicen que usan herramientas: hay que probar el elegido y avisar si no puede.

> [!IMPORTANT]
> Sus [condiciones de prueba](https://assets.ngc.nvidia.com/products/api-catalog/legal/NVIDIA%20API%20Trial%20Terms%20of%20Service.pdf), del 19 de septiembre de 2025, permiten solo probar y evaluar, prohíben mandar datos personales y dicen que lo escrito se usa para mejorar sus productos, también sus modelos.

Por eso, con NVIDIA:

- La página lo dice antes de pegar la clave.
- Leer notas, calendario y equipo queda apagado, con el motivo a la vista.
- No se ofrece como opción recomendada.

El límite de 40 pedidos por minuto lo cuentan usuarios en su foro; NVIDIA no lo documenta. No escribirlo en la interfaz.

### 2.3 Elegir el modelo

**Leído.** La lista ya se pide al servicio, pero está detrás de «Ver los modelos…», y la fila «Modelo» pide escribir el nombre.

- «Modelo» pasa a ser un selector con buscador. Se carga solo al conectar y al abrirlo, y recuerda la última lista para abrir enseguida.
- Cada modelo muestra si es gratis, si usa herramientas, si ve imágenes y cuánto texto le entra, cuando el servicio lo dice. OpenAI solo da el nombre: no inventar lo demás.
- «Escribir otro nombre» queda al final.
- El mismo selector, en chico, arriba de la conversación.

### Se da por terminada

Servidores de mentira para entrar, cancelar, clave vencida, límite agotado y listas raras. Después, una cuenta real de OpenRouter y una clave de NVIDIA, que pone la persona.

---

## 3. El chat

Hoy muestra títulos, listas, citas, negrita, código y enlaces, y permite copiar y reintentar. La conversación se pierde al cerrar VEIL.

1. **Respuestas.** Tablas, listas anidadas y con casillas, fórmulas simples, y código con colores, nombre del lenguaje y botón de copiar. Las fuentes, como fichas.
2. **Conversar.** Editar lo ya preguntado y volver a mandarlo, reintentar con otro modelo, y un botón para volver al final. Arrastrar o pegar una imagen cuando el modelo las ve.
3. **Lo que hace.** Cada cosa que consulta o cambia se ve como un paso con su icono, que se puede abrir, en vez de un texto gris.
4. **Conversaciones.** Lista con buscador, título y borrar. Guardarlas es una decisión de la persona: apagado de fábrica, cifradas en el equipo, y «Apagar todo» las borra.
5. **Al empezar.** Tres sugerencias según lo que está permitido, en lugar de una página vacía.
6. **Aspecto.** Ancho regulable, más aire, tipografía propia para leer y aparición suave del texto, que respeta `motion`.

Se dibuja como el resto de VEIL, sin navegador: abre al instante y no suma memoria.

**Decisión pendiente: mostrar lo que el modelo crea.** ChatGPT y Claude muestran en vivo una página que escriben. VEIL podría hacerlo con `veil-scene.exe`, sin red, y ofrecer «Usar como fondo». Pide ampliar la regla de `AGENTS.md`, que hoy deja usar WebView2 solo para fondos.

---

## 4. La mascota

Un personaje hecho con el logo: el sol es la cara y el velo de vidrio, la capucha. Se dibuja por código, toma los colores del tema y se ve bien a 20 y a 200 píxeles.

| Momento | Qué hace |
|---|---|
| En reposo | Respira y parpadea cada tanto |
| El puntero cerca | Lo mira |
| Escucha | Se inclina y el velo se mueve con la voz |
| Piensa | El sol gira despacio |
| Habla | Mueve la boca con el volumen de la voz |
| Terminó algo | Festeja un segundo |
| Falló o no hay red | Se apaga un poco, con el motivo en palabras |
| De noche o en No molestar | Duerme |

- **En la barra** es el icono del asistente. Al abrir el panel, crece hasta su lugar arriba de la conversación.
- **También** en la isla mientras habla y, si se quiere, como widget.
- Se puede elegir entre mascota, logo quieto o el icono de ahora. Con `motion` apagado queda en una pose.
- **Costo.** Sin nada que contar no dibuja. Meta: no sumar CPU medible en reposo.

**Antes de programarla**, tres bocetos en imagen para que Danro elija uno y le ponga nombre.

---

## 5. Fondos HTML interactivos

**Leído. Hoy se puede a medias:**

| | Hoy |
|---|---|
| Un HTML bajado de internet | No entra: pide una ficha y una `vista.jpg` de 640 × 360 |
| Seguir al ratón | Sí, si la ficha pide `mouse`, y solo sobre el escritorio vacío. Encima de una ventana, el ojo deja de mirar |
| Clics | Con un interruptor general, para todas las escenas |
| Rueda, clic derecho y teclado | No |
| Archivos que la página pide a internet | No: las escenas no tienen red |

**Qué hacer:**

- **«Agregar un HTML…»** acepta un archivo o una carpeta. VEIL escribe la ficha y saca la vista.
- **Un botón «Interactivo» en cada escena**, con tres lugares: quieto, sigue al ratón, y ratón con clics y rueda. Reemplaza al interruptor general.
- **«Mirar también sobre las ventanas».** Manda solo la posición del puntero, no qué hay debajo ni los clics. La página no tiene red, así que no puede contarlo.
- Si la página pide algo a internet, decir qué archivo falta en vez de mostrar un fondo roto.
- Siguen igual la prueba de 15 segundos, la pausa con pantalla completa y el ahorro con batería.

**Se da por terminada** con una escena de prueba de un ojo, otra con botones y otra que pide una biblioteca de internet, en el escritorio oculto.

**Hecho.** Las tres escenas están en `tests/escenas/` y las recorre `--check-walls`. Falta probarlo con un ratón de verdad sobre el escritorio real: las pruebas inventan el puntero.

---

## 6. Modelos de voz

Hay dos cosas para elegir por separado: **quién entiende** y **quién habla**. Los pesos se leyeron en Hugging Face el 1 de enero de 2027.

### Quién entiende

| Nivel | Modelo | Descarga | Español: palabras mal, según sus autores | Licencia |
|---|---|---|---|---|
| Liviano, el de ahora | [TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) | 34 MB | 5,7 % en FLEURS | Apache 2.0 |
| Medio | [Canary 180M Flash](https://huggingface.co/istupakov/canary-180m-flash-onnx) | 219 MB | Sin leer | CC BY 4.0 |
| Potente | [Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) | 660 MB y 2 GB de memoria | 3,4 a 4,4 %, según la prueba | CC BY 4.0 |

Las cifras son de cada autor y las pesadas son del modelo sin comprimir. Antes de elegir, medir los tres con las mismas grabaciones.

### Quién habla

| Modelo | Descarga | Español | Qué cuidar |
|---|---|---|---|
| Voces de Windows, las de ahora | Nada | Sí | Suenan a máquina |
| [Supertonic 2](https://huggingface.co/Supertone/supertonic-2) | 263 MB | Sí | Licencia OpenRAIL-M, con usos prohibidos |
| [Supertonic 3](https://huggingface.co/Supertone/supertonic-3) | 398 MB | Sí | La misma licencia. Sus autores dicen que anda bien sin placa de video |
| [Kokoro 82M](https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX) | 92 MB | Su ficha solo declara inglés | Ver si pasar el español a sonidos obliga a usar código GPL |

Descartados por ahora: Pocket TTS, porque su descarga pide una cuenta, y Piper, porque una comparación lo da como GPL 3.

### Cómo

- Todos los nuevos necesitan **ONNX Runtime**, que VEIL no usa hoy. Se baja junto con el primer modelo que lo pida y se carga solo en el proceso `--escuchar`. La descarga de VEIL no crece.
- «Recomendado para este equipo» sale de medir: después de bajarlo, entiende una frase grabada y dice cuánto tardó. Si tarda más que la frase, propone uno más liviano.
- Cada modelo muestra peso, memoria e idiomas antes de bajarlo, con la suma comprobada, y se borra desde el mismo lugar.
- Escuchar una muestra antes de elegir la voz.

**Puerta:** primero una prueba suelta con Parakeet y Supertonic en español, midiendo memoria, demora y calidad. Si no mejora lo de ahora en el equipo de Danro, la etapa se queda solo con la elección de voz.

---

## Lo que tiene que decidir o dar Danro

| Cuándo | Qué | Propuesta |
|---|---|---|
| Ahora | Una foto de la pantalla en los dos equipos con el espacio abajo | Dice si son los 10 píxeles del dock o los 48 de la barra |
| Etapa 1 | Permiso para crear la tarea de inicio en su equipo y reiniciar | Sí: sin un reinicio real no se puede dar por arreglado |
| Etapa 2 | Entrar en OpenRouter y pegar una clave de NVIDIA | Lo hace Danro en la página de VEIL, nunca en el chat |
| Etapa 3 | Guardar conversaciones | Apagado de fábrica |
| Etapa 3 | Mostrar páginas creadas por el modelo con WebView2 | Sí, sin red y en el proceso aparte |
| Etapa 4 | Cuál de los tres bocetos, y su nombre | Se elige viendo las imágenes |
| Etapa 6 | Oír las voces y grabar unas frases | Con su permiso: suena y abre el micrófono |

## Qué falta probar

Todo lo de la 1.4 pasó sus pruebas en un escritorio oculto, contra servicios de mentira y con un puntero inventado. Esto pide una cuenta, un equipo o una persona de verdad:

| Qué | Por qué no se pudo |
|---|---|
| Entrar en OpenRouter y usar una clave de NVIDIA | La cuenta es de cada uno |
| Un fondo interactivo con el ratón de verdad, sobre los iconos de Explorer | No se prueba en la pantalla de quien trabaja |
| Un paquete de Lively de los que se bajan | Solo se probó una carpeta armada igual |
| Bajar las voces naturales y oírlas por el parlante | Son 498 MB y suenan |
| Un equipo lento, y uno sin Visual C++ | No hay uno acá |
