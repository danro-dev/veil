# Arquitectura nativa

## Decisión 002 · Rust y Win32

Se reemplazó el prototipo PySide6/QML de `45a1527`. Rust controla las ventanas, el renderizado y la interacción. La elección prioriza el requisito de una sola implementación en Rust y el acceso a la Shell. No hay una comparativa de Tauri, Qt y Win32 en condiciones equivalentes.

La [separación del dock de end-4](https://github.com/end-4/dots-hyprland/tree/main/dots/.config/quickshell/ii/modules/ii/dock) inspiró la división de presentación y comportamiento. La paleta es propia; no implementa el algoritmo HCT de Material Color Utilities.

| Módulo | Responsabilidad |
|---|---|
| `main.rs` | Bucle de Windows, exclusión por mutex, disposición por monitor, temporizadores, entradas y cambios de configuración |
| `shell.rs` | Lectura de Taskband y accesos directos, COM, iconos, AUMID, enumeración y activación |
| `draw.rs` | DIB BGRA premultiplicado, GDI+, ventanas por capas, caché de imágenes y exportación PNG |
| `theme.rs` | Validación TOML, persistencia por reemplazo y colores |
| `dock.rs` | Geometría en los cuatro bordes, curva de ampliación, crecimiento y rebote de iconos, pruebas de puntero y dibujo |
| `dodge.rs` | Decisión de ocultar o mostrar el dock a partir de lo observado y del tiempo. Sin llamadas a Windows |
| `glass.rs` | Desenfoque del fondo con la composición de Windows, silueta, orden y condiciones para apagarlo |
| `shade.rs` | Sombra en una ventana que deja pasar los clics, con el interior vacío |
| `themes.rs` | Temas de fábrica y propios, contraste, importar y exportar |
| `ambient.rs` | Claro u oscuro y tamaño de texto de Windows, y horario |
| `profiles.rs` | Perfiles: qué guardan, qué respetan y la lista de cambios |
| `dress.rs` | Probar y aplicar temas, medidas rápidas, proporción, iconos y archivos |
| `dialogs.rs` | Abrir y guardar archivos en otro hilo |
| `icons.rs` | Copia de iconos propios y nombres |
| `knob.rs` | Medidas editables: nombre, límites, paso y conversión. Lo usan la validación, el panel, la rueda y la búsqueda |
| `motion.rs` | Entrada y salida reversibles y respeto a las animaciones de Windows |
| `panel/mod.rs` | Paneles, objetivos, realces, ayudas y acciones compartidas |
| `frame.rs` | La ventana de Personalización: marco, lugar guardado y cambio de superficie con los paneles |
| `update.rs` | Buscar, bajar y comprobar la versión nueva, y decidir cuándo instalarla |
| `panel/settings.rs` | Personalización: secciones, filas declarativas, buscador y marcas de cambio |
| `panel/look.rs` | Galería, miniaturas dibujadas con el código real e importación con antes y después |
| `adjust.rs` | Guardar, deshacer, restablecer, escribir y reordenar desde Personalización |
| `config.rs` | Lectura, migración, copias, diferencias por clave e historial de 20 estados |
| `catalog.rs` | Identificadores, títulos, sinónimos y acciones compartidas por búsqueda, atajos, menús y módulos |
| `menus.rs` | Contenido de cada menú y preferencias de la persona. Sin ventanas |
| `menu.rs` | Ventana de menú y submenú: lugar, teclado, triángulo, confirmación y deslizadores |
| `recent.rs` | Documentos recientes por aplicación en un hilo propio |
| `keeper.rs` | Que la barra de Windows siga oculta: reintentos, motivos y avisos |
| `logon.rs` | Abrir con Windows: la tarea al entrar y cuánto tardó en verse |
| `zones.rs` | Encontrar una zona horaria por país, ciudad o diferencia |
| `modules.rs` | Módulos de la barra, zonas, listas por pantalla y reparto del ancho |
| `editor.rs` | Modo de edición de la barra: huecos, arrastre, bandeja y teclado |
| `hints.rs` | Ayudas breves de la barra y de los botones con icono |
| `hotkey.rs` | Registro del atajo con Win32, detección de conflictos y liberación |
| `search.rs` | Categorías, prefijos, filas y selección por identidad |
| `rank.rs` | Puntaje de coincidencias, errores de tipeo y uso con media vida de 14 días |
| `calc.rs` | Cuentas y conversiones con un analizador propio |
| `apps.rs` | Aplicaciones instaladas de Inicio, Store y programas sueltos, copia guardada y avisos de cambio |
| `files.rs` | Índice de Windows por OLE DB, en su hilo y solo de lectura |
| `clips.rs` | Historial de copias en memoria, con exclusiones y pausa |
| `launcher.rs` | Contenido y grilla del lanzador. Sin ventanas |
| `overview.rs` | Medidas y dibujo de la vista general, el lanzador, lo copiado y el cambiador, con miniaturas DWM |
| `view.rs` | Entrada, fuentes y acciones de esa ventana |
| `check.rs`, `check/walls.rs`, `check/desk.rs`, `check/control.rs`, `check/last.rs`, `check/long.rs`, `check/mono.rs` | Pruebas interactivas en compilaciones de desarrollo, con puntero ficticio. La última hace clics y teclas al azar |
| `net.rs`, `vault.rs` | Pedidos por internet con WinHTTP y claves en el Administrador de credenciales. Los usan solo las funciones que la persona enciende |
| `weather.rs`, `weather/` | Clima: buscar el lugar, pedir, guardar lo último y dibujar el cielo |
| `agenda.rs`, `agenda/` | Calendario: eventos, repeticiones, zonas horarias, `.ics`, suscripciones, recordatorios y frases |
| `panel/agenda.rs`, `panel/calendar.rs` | Página Calendario y el mes chico del reloj |
| `mind.rs`, `mind/` | Asistente: servicios, respuesta en vivo, lista cerrada de acciones y texto con formato. `plan.rs` y `plan/`: la cuenta de ChatGPT |
| `mind/side.rs`, `mind/style.rs` | Dónde se abre el panel del asistente y cuándo se corre; y qué puede cambiar del aspecto |
| `mind/web.rs`, `mind/machine.rs` | Las fuentes y la búsqueda en Wikipedia; y la foto del equipo que lee el asistente |
| `mind/hands.rs`, `desk/pages.rs` | Lo que el asistente hace con las notas, las tareas y el calendario: permisos, pedidos y deshacer; y los archivos de notas y listas sin su widget |
| `voice.rs`, `voice/` | Hablarle: `pack.rs` baja el reconocedor, `helper.rs` es el proceso que escucha y habla, `mic.rs` el micrófono, `mouth.rs` las voces de Windows y `choose.rs` quién contesta |
| `voice/natural.rs`, `voice/natural/` | Las voces que se bajan: `pack.rs` la descarga, `runtime.rs` ONNX Runtime, `text.rs` del texto a números, `model.rs` las cuatro redes y `sound.rs` los parlantes |
| `vendor/tinyasr/` | El reconocedor de voz, copiado sin cambios |
| `seal.rs` | Azar, SHA-256, firma RSA y base64 para direcciones, con lo que trae Windows |
| `hooks.rs`, `hooks/` | Automatizaciones, flujos de n8n, temas de ntfy y buzón local |
| `island.rs`, `island/` | La isla: qué se sabe, dibujo, resortes, ventana, privacidad y archivos soltados |
| `plates.rs`, `signs.rs`, `charm.rs`, `tone.rs`, `draw/ink.rs` | Estilos y dibujos de los iconos, adornos, colores perceptuales y trazos |
| `desk/craft.rs`, `desk/art.rs`, `desk/kept.rs`, `draw/letters.rs` | Materiales, capas guardadas y letras de los widgets |
| `panel/home.rs` | Inicio de Personalización: cómo está hoy cada cosa y a dónde ir |
| `library.rs` | Imágenes de la persona: recorrido, miniaturas, colores y copias desenfocadas, en dos hilos |
| `wallpaper.rs` | Fondo de Windows con `IDesktopWallpaper`, en su hilo: leer, cambiar, guardar el original y volver |
| `scene.rs` | Ficha de una escena: validación, permisos, opciones e importación. La comparten los dos ejecutables |
| `adopt.rs` | Agrega una página que no se escribió para VEIL: busca cuál abrir, la copia, le escribe la ficha y pide su vista |
| `stage.rs` | Proceso de la escena visto desde VEIL: cuándo abre, se detiene o cierra, mensajes, fallos y consumo |
| `job.rs` | Encierro del proceso con cierre automático y tope de memoria |
| `backdrop.rs` | Une la página Fondos con lo anterior: prueba de colores, momentos del día y prueba de 15 s |
| `panel/backgrounds.rs` | Página Fondos, con las filas de Personalización |
| `bin/veil-scene/` | Segundo ejecutable, el único que carga WebView2: ventanas, encierro de la página, ratón y ritmo |
| `desk.rs` | Contrato de un widget, los de fábrica, sus opciones y su lugar guardado |
| `desk/grid.rs` | Celdas, choques y pantallas ausentes. Sin ventanas |
| `desk/live.rs` | Una ventana por widget: orden, qué se ve, un solo reloj, ratón, teclado y escenas en recuadros |
| `desk/edit.rs`, `desk/orders.rs` | Modo edición, y lo que se pide desde menús y Personalización |
| `desk/text.rs`, `desk/notes.rs` | Edición de texto con deshacer y guardado en archivo |
| `rest.rs` | Vista de reposo: cuándo entra, sale y bloquea, dibujo y protector de pantalla |
| `audio.rs` | Volumen general en su hilo, con aviso de cambios (`IAudioEndpointVolumeCallback`) y seguimiento de la salida elegida |
| `light.rs` | Brillo: WMI para el panel y DDC/CI para monitores externos |
| `quick.rs`, `control.rs` | Mosaicos, radios de WinRT en su hilo, estado leído, confirmaciones y edición |
| `blue.rs` | Bluetooth en su hilo: vinculados, búsqueda, vinculación con número y batería |
| `drives.rs` | Discos y tarjetas que se pueden sacar, en su hilo: cuáles son, cómo se expulsan y quién los tiene en uso |
| `output.rs` | Salida y micrófono predeterminados, y conectar un audio Bluetooth |
| `night.rs` | Luz nocturna: lectura y cambio estrictos del dato de Windows |
| `panel/devices.rs` | Páginas Bluetooth y Salida y micrófono |
| `mixer.rs` | Volumen, silencio y medidor por aplicación |
| `osd.rs` | Píldora del indicador, en una ventana que deja pasar los clics |
| `notices.rs` | Avisos de Windows con `UserNotificationListener`, en su hilo |
| `spaces.rs` | Espacios de trabajo, disposiciones y el hilo que mueve ventanas |
| `rules.rs` | `decide` puro, cambios prestados y su devolución |
| `extras.rs` | Carpetas, Papelera, separadores y acciones del dock |
| `short.rs`, `picker.rs`, `corners.rs` | Temporizador, mantener despierto y notas; cuentagotas; esquinas |
| `quiet.rs` | Cuándo callarse, y soltar o retomar hilos y relojes. Lo comparte el bloqueo de la sesión |
| `compat.rs` | Comprobación de solo lectura de las cuatro partes de Windows sin contrato, su reserva y su estado |
| `setup.rs`, `leave.rs` | Instalar, actualizar, quitar y abrir con Windows |
| `bin/veil-instalar/` | El instalador: `main.rs` lleva los pasos, `stage.rs` dibuja y `window.rs` pone los controles y las animaciones |
| `welcome.rs`, `panel/welcome.rs` | Bienvenida, novedades y pregunta del segundo día |
| `brand.rs`, `build.rs` | El logo, a color y de un tono, y su icono; y versión, icono y manifiesto dentro del ejecutable |
| `uia.rs`, `reader.rs` | Proveedor UI Automation: la copia publicada, y de lo dibujado a lo que se lee |
| `reach.rs` | Entrar en la barra y el dock con el teclado |
| `privacy.rs` | Fuentes que se leen, apagarlas y borrar lo anotado |
| `panel/about.rs` | Acerca de, ayuda y licencias incluidas en el programa |
| `shots.rs` | Capturas del README, solo en desarrollo |
| `lang.rs` | Idioma elegido, `tr!`, `say!`, `pick`, decimales y porcentajes. Lo usan los tres ejecutables |
| `lang/en.rs` | Cada texto fijo en español con su versión en inglés, ordenados |
| `brand.rs` | Logo en color, desde el icono incluido, y marca de un color |
| `system.rs` | Core Audio, conectividad WinRT, distribución de teclado, energía, calendario y atajos explícitos |
| `tray.rs` | Lectura UI Automation en un hilo COM MTA. La selección incluye versión, posición y comprobación del nombre original. |
| `peek.rs` | Grupo DWM sin cambio de foco, tolerancia al cruce del puntero y liberación al cerrar |
| `drag.rs` | IDropTarget de OLE para activar ventanas; rechaza cualquier transferencia de datos |
| `appbar.rs` | Registro opcional de VEIL con ABM_NEW, negociación de área, ABM_REMOVE al liberar y barras secundarias |
| `bar.rs` | Medidas y formas de la barra, dibujo por módulos y zonas de clic |
| `monitor.rs` | Hilo COM con canales acotados para el estado de audio, energía, conectividad y ventanas |
| `wifi.rs` | Redes visibles y solicitud de conexión con un perfil guardado, mediante Native Wi-Fi |
| `taskbar.rs` | Auxiliar de ocultamiento, vigilancia del proceso principal, copia del estado y restauración |

## Decisión 036 · Medir lo que gasta un fondo

Quien prueba VEIL notó que con fondos y widgets la computadora trabaja más. Se midió con `recetas/consumo.py`, que suma VEIL, el fondo y Windows por separado, en el equipo de desarrollo (Ryzen 5 4600H, GTX 1650, 1920×1080).

| Fondo | Memoria, 1.3.1 | Memoria, 1.4 | Placa, 1.3.1 | Placa, 1.4 |
|---|---:|---:|---:|---:|
| Luciérnagas | 1078 MB | 330 MB | 12,4 % | 10,6 % |
| Nieve | 680 MB | 274 MB | 12,0 % | 9,2 % |
| Neón | 189 MB | 149 MB | 23,1 % | 18,3 % |
| Sakura | 219 MB | 173 MB | 11,2 % | 11,4 % |
| Seda | 120 MB | 98 MB | 17,4 % | 13,1 % |

Es una corrida de siete segundos por caso; la placa varía un par de puntos entre corridas. Con Constelación y ocho widgets en la pantalla, el procesador de los tres sumados pasó de 4,5 a 3,3 %.

- **La memoria se iba en lienzos.** Una escena que lee los píxeles de un lienzo cada cuadro los trae de la placa: con `willReadFrequently` quedan en la memoria común. Y ninguna dibuja más puntos que los que se ven.
- **El dock tapado no trabaja.** Con una ventana encima deja de mirar y de repintar: de 0,15 a 0,05 % del procesador.
- **El cristal no es el gasto.** Con `glass` y con `plain` Windows usa la misma placa (11,1 %) sobre un fondo en marcha. Por eso no se apaga: no ganaría nada y se vería distinto. Lo que cuesta es componer una pantalla que cambia entera.

## Decisión 035 · Más servicios, y el modelo de una lista

- **OpenRouter entra por su página.** Usa PKCE con una vuelta a un puerto local que se abre para eso y se cierra al terminar. La clave que devuelve va al Administrador de credenciales. Nadie copia nada.
- **NVIDIA, con freno.** Sus condiciones son de prueba y prohíben datos personales. El permiso de leer lo de la persona no se puede encender mientras ese sea el servicio.
- **La lista la da el servicio.** Cada uno la publica distinto; `mind/shelf.rs` los lleva a una misma forma. Lo que no dice, no se inventa: un modelo del que no se sabe si ve imágenes no lleva la marca.
- **Nada se cambia solo.** Si un modelo gratis está lleno se dice y se ofrece otro. Pasar la pregunta a otra empresa sin avisar no es un arreglo.

## Decisión 034 · Una mascota dibujada con el código

Dos personajes, Vel y Tul, en lugar de un icono. Sin imágenes ni videos: son curvas con resortes, así sirven a cualquier tamaño, toman el acento del tema y pesan lo que pesa su código.

- **Un muñeco, dos cuerpos.** `mascot.rs` tiene el estado, los resortes y los gestos que los dos comparten: respirar, parpadear, mirar, saludar, pensar, hablar, festejar, dormir. `mascot/cast.rs` dibuja a cada uno con esas medidas. Un estado nuevo se escribe una vez.
- **Uno solo en marcha.** `mascot/stage.rs` guarda el personaje del hilo. Lo muestran la barra, la isla y el panel, y nunca se contradicen: los tres miran el mismo.
- **Se repinta ella, no la ventana.** Al dibujar el panel se guarda lo que queda detrás. Cada cuadro devuelve ese pedazo, la dibuja y presenta solo esas filas. En el panel un cuadro lleva unos 7 ms en una compilación de desarrollo; en la barra, 0,7.
- **Quieta no cuesta.** Sin nada que contar baja a unos pocos cuadros cada tanto, para parpadear, y a ninguno con las animaciones apagadas, con No molestar o sin nadie mirando. `--check-pet` cuenta los cuadros.
- **No mira el escritorio.** El puntero le llega solo cuando ya está sobre el panel.

## Decisión 033 · Mostrar lo que el modelo crea, encerrado igual que un fondo

Una página que escribe el modelo es código de nadie: puede estar mal o querer salir. VEIL ya tenía dónde abrir algo así. `veil-scene.exe` no tiene red, no abre ventanas ni descargas, niega los permisos y corre con un tope de memoria.

- **El mismo encierro.** La página se escribe en `cache/pagina` con una ficha y se abre en una ventana. Nada de lo que `tests/escena.rs` prueba contra una escena hostil cambia.
- **Con teclado, y solo ahí.** Una escena nunca lo recibe, porque lo que se escribe en el escritorio no es para ella. Esta la abrió la persona, tiene título y está adelante: `--teclado` se lo da. `Spec::arguments` no lo pasa si el lugar no es una ventana.
- **Sin archivos de afuera.** El modelo lo sabe de entrada. Si igual pide uno, VEIL dice cuál falta.
- **De fondo, por el camino de siempre.** «Usar como fondo» pasa por `adopt.rs`, igual que un HTML que alguien bajó: le saca la vista y, si es la primera vez, pregunta si tapa los iconos.

## Decisión 032 · Voces naturales, aparte y a pedido

Las voces de Windows se entienden, pero suenan a máquina. [Supertonic 3](https://huggingface.co/Supertone/supertonic-3) habla 31 idiomas con diez voces, sin internet y con el procesador de cualquier equipo de estos años. Entregarla con VEIL multiplicaría por muchas veces lo que pesa para algo que no todos quieren.

- **Se baja, no viene.** Son 498 MB: el modelo desde Hugging Face y `onnxruntime.dll` del [`.zip` de Microsoft](https://github.com/microsoft/onnxruntime/releases/tag/v1.32.0), las dos cosas de versiones fijas. Cada archivo se escribe a medida que llega, con `.parte` al final, y toma su nombre recién con la suma SHA-256 comprobada. Un corte sigue desde donde quedó; un archivo que no coincide se borra. Quedan 417 MB en `voz/natural`.
- **Sin bibliotecas nuevas.** ONNX Runtime se abre a mano, con la tabla de funciones de su interfaz en C, que solo crece al final: por eso sirve la misma declaración para versiones distintas. Se pide la 17. No manda datos de uso: se apagan al abrirla.
- **En el proceso que se va.** Solo lo carga `veil.exe --escuchar`. Usa unos 500 MB mientras habla y los suelta al minuto de no hacerlo; el proceso se cierra solo a los 90 segundos. Trabaja con cuatro hilos a lo sumo. Cuando se le habla a VEIL y va a contestar con una natural, se abre mientras la persona habla.
- **De a una frase.** La primera suena mientras se preparan las demás. Callarla vacía lo que iba a sonar y corta la cuenta a mitad de camino: 6 ms en la prueba.
- **Siempre hay quien conteste.** Si falta un archivo, no abre o el proceso se cae, lo que quedaba por decir lo dice la voz de Windows, el motivo aparece una vez y en esa sesión no se vuelve a intentar hasta que la persona la elija de nuevo.
- **Medir, no prometer.** Al terminar la descarga prepara tres frases sin que suenen y guarda en `medida.toml` lo que tardó la mejor. Si demora más que lo que dura la voz, avisa que el equipo es lento y aconseja una de Windows. No cambia la elegida.
- **Igual que el original.** `referencia.json` tiene frases y los números que les da el programa de sus autores. Con `VOZ_NATURAL` en la carpeta del modelo, una prueba compara además el sonido muestra por muestra, con el mismo ruido de partida, y con `VOZ_MODELO` lo hace entender por el reconocedor. En la computadora de desarrollo (Ryzen 5 4600H) un segundo de voz lleva entre 0,37 y 0,56 segundos; con una compilación al lado llegó a 1,3.
- **La licencia.** El modelo es [OpenRAIL-M](https://huggingface.co/Supertone/supertonic-3/blob/main/LICENSE): gratis, también para trabajar, con una lista de usos prohibidos en su anexo A, como hacerse pasar por alguien sin su permiso. Los ajustes llevan a esa página antes y después de bajarlo. ONNX Runtime es MIT. Su biblioteca necesita Microsoft Visual C++; si no está, los ajustes lo dicen y llevan a su página.
- **Kokoro quedó afuera.** Su ficha solo declara inglés, y el español necesita código GPL, que no se puede combinar con VEIL.

## Decisión 031 · Actualizarse solo, sin servidor propio y con vuelta atrás

Danro pidió que VEIL se actualizara solo, con un interruptor. Es la primera conexión encendida de fábrica, y la primera vez que VEIL reemplaza su propio programa sin que nadie mire.

- **La lista publicada es el servidor.** `SHA256.txt` ya dice qué versión hay y qué suma tiene. Pedirlo por `releases/latest/download` no gasta el límite de la API de GitHub, no manda ningún dato y deja afuera las versiones previas. El formato lo escribe `empaquetar.cmd`: si cambia, las copias instaladas dejan de enterarse.
- **Reemplaza el instalador nuevo, no el VEIL viejo.** Un programa abierto no puede cambiarse entero a sí mismo, y el instalador ya sabía hacerlo sin dejar la carpeta a medias. `--actualizar` usa ese mismo `swap`, sin ventanas.
- **Qué se confía.** La suma y el archivo vienen del mismo lugar, por https: protege de una descarga cortada o cambiada en el disco, no de alguien con acceso al proyecto en GitHub. Es lo mismo que bajarla a mano. Una firma propia lo mejoraría y queda pendiente.
- **Una versión rota no deja a nadie sin dock.** `setup::install::renew` guarda en memoria los archivos de antes, abre la nueva con `--recien-puesta` y la mira treinta segundos. Mientras tanto, el reinicio tras un fallo queda apagado: si no, los dos correrían a la vez. Una que se traba sin cerrarse no se detecta.
- **Nunca cierra a la fuerza.** Si VEIL no contesta, no cambia nada y lo dice en Avanzado.
- **Un reloj aparte.** Con la pantalla apagada o la sesión bloqueada VEIL ignora sus relojes, y ese es el mejor momento para instalar. `update::TICK` es la excepción.
- **Prueba:** un servidor de mentira en las pruebas y en `--check-version`; el relevo, con el instalador de desarrollo, `--probar` y `--partes <carpeta>` en carpetas de prueba. `the_real_list_is_understood` lee la lista publicada de verdad, solo con `VEIL_RED=1`.

## Decisión 030 · Una ventana de verdad, dibujada por VEIL

Personalización era un panel: tapaba todo, no se movía y se cerraba al tocar afuera. Danro pidió que fuera un programa como cualquiera.

- **El marco es de Windows, el dibujo es de VEIL.** `VeilWindow` es una ventana común, con borde y botones, a la que `WM_NCCALCSIZE` le quita el título. `WM_NCHITTEST` dice qué parte es título, borde o botón ampliar. Mover, estirar, minimizar, acomodar contra un costado, la sombra y las esquinas los hace Windows: no hay una imitación que mantener.
- **Dos superficies, un solo `Panel`.** La ventana convive con los paneles. En lugar de duplicar el estado, `panel::Face` guarda lo que es de cada superficie (página, lista, foco, objetivos) y `Ui::swap_to` las cambia antes de atender un mensaje. El resto del código sigue hablando con un solo panel.
- **Mientras se la arrastra, VEIL sigue.** Windows corre su propio bucle mientras dura el arrastre. `frame::lend` le presta la interfaz al procedimiento de la ventana, que reparte relojes y mensajes. Sin eso, el reloj, la música y el dock se congelaban con la mano apoyada.
- **Sin icono ni lugar especial en el dock.** `shell::collect` deja pasar esa clase aunque sea del mismo proceso, y la agrupa como «VEIL». El menú no ofrece otra ventana ni abrirla como administrador.
- **El lugar es un dato de la persona.** `ventana.toml` guarda la medida sin ampliar. Al abrir se ajusta a las pantallas que haya. «Borrar datos…» y el instalador lo conocen. Los espacios de trabajo no la mueven.
- **Prueba:** `--check-ventana` la mueve, estira, amplía, minimiza y cierra en un escritorio oculto; `--check-mono` la agarra de los bordes al azar; `--preview --solo-ventana` la dibuja en cuatro tamaños.

## Decisión 029 · Lo que se quiere no es lo que se pudo

Hasta la 1.3.0, un fallo del auxiliar guardaba `replace_taskbar = false`. En dos equipos ajenos la barra de Windows quedó a la vista para siempre y nadie supo por qué.

- **El ajuste es de la persona.** `keeper.rs` lleva la cuenta de los fallos y nunca escribe la configuración. Solo la cambian la persona, el atajo de recuperación y `Restaurar barra.cmd`.
- **El auxiliar dice por qué termina.** `taskbar::run` devuelve un `Why`, que es su código de salida: insistió y otro programa la muestra, hay otra copia, Windows contestó algo desconocido, no se pudo anotar el estado. Va al registro, al diagnóstico y a Avanzado.
- **Esperar en lugar de rendirse.** VEIL abre antes que Explorer, así que no encontrar la barra es lo normal. No se toca nada hasta tener una barra a la vista y haber anotado cómo estaba. Sin el atajo libre se la oculta igual: también vuelve desde el logo.
- **La franja que Explorer no suelta.** `reclaim` devuelve al área útil solo un espacio que mide lo mismo que una barra de Windows que VEIL ocultó. Lo que apartó otro programa queda apartado.
- **Abrir al entrar, con una tarea.** La carpeta de Inicio se atiende después de todo lo anotado en el registro: en el equipo de Danro, dos minutos y cuarenta segundos después de Explorer. `logon.rs` crea una tarea del propio usuario con prioridad 4 y sin demora. Lleva el nombre de la persona porque las tareas son de todo el equipo. Las pruebas la validan con `TASK_VALIDATE_ONLY` y no guardan ninguna.
- **Lo que depende de Explorer, después.** Las escenas debajo de los iconos esperan el escritorio hasta 90 segundos en lugar de fallar tres veces y apagarse.

## Decisión 028 · Buscar aparte y mirar sin tocar

Buscar en internet y mirar el equipo son útiles juntos y peligrosos juntos: una página puede pedirle a la IA que mande afuera lo que sabe de acá.

- **La búsqueda es otro pedido.** `Service::find` le manda al mismo servicio solo la pregunta, con su buscador como única herramienta: Claude con `web_search`, OpenAI y el plan de ChatGPT con la suya por `responses`. La página nunca está en el mismo pedido que las herramientas de VEIL ni que la conversación. A la charla vuelve un resumen dentro de `<document>`, como cualquier texto ajeno.
- **Wikipedia para los demás.** Una dirección compatible u Ollama no tienen buscador. `mind/web.rs` le pregunta a la API de Wikipedia, primero en el idioma de VEIL. No sirve para noticias ni precios; a cambio no hace falta otra cuenta ni otra clave.
- **Lo que sale se ve.** Leer notas, calendario o equipo enciende `mind.foreign`, y desde ahí cada búsqueda espera un sí con el texto a la vista. Lo encontrado en internet no lo enciende: no dice nada de la persona.
- **Fuentes por número.** El modelo escribe `[1]` y no direcciones; `Turn::sources` tiene las de verdad, que llegan en las citas del servicio. Así no puede inventar un enlace. Al copiar o guardar en una nota van las direcciones; al leer en voz alta, los números no se dicen.
- **El equipo es una foto.** `mind/machine.rs` solo tiene lecturas: no hay una función que cambie algo. Mide el procesador durante 1,2 segundos en otro hilo. No manda el nombre de los discos: Google Drive pone ahí el correo de la persona, y lo encontró `--check-links`.
- **Lento sin trabar.** Las dos cosas corren en otro hilo (`Errand`), cada una con su propio freno, y Parar las suelta.
- **Prueba:** `--check-links`, con un servicio y una Wikipedia de mentira.

## Decisión 027 · Un panel al costado que convive con las ventanas

El asistente se usa mirando otra cosa: tiene que poder quedarse abierto sin portarse como un menú.

- **La misma ventana que las demás páginas.** `mind/side.rs` solo decide dónde va, cuánto mide y cuándo se corre. Una segunda ventana habría duplicado el teclado, el foco y la accesibilidad del panel. A cambio, otra página ocupa su lugar y al cerrarla vuelve (`away`).
- **`over()` y no `opened()`.** Lo que pregunta «¿hay algo de VEIL encima?» no cuenta al panel fijado cuando el teclado está en otra ventana: el dock, las miniaturas, la isla y las teclas rápidas siguen igual. `give_way` cierra lo que estorba y a él lo deja.
- **El alto es de la pantalla.** `strip` toma la franja entre la barra y el dock, del lado elegido, con 10 píxeles de aire. En una pantalla muy baja no se recorta: se achica entero.
- **El aspecto es una tabla.** `mind/style.rs` tiene cada cosa con su clave, su nombre y lo que admite; de ahí salen el esquema que ve el modelo, con el valor de ahora, la lectura de lo que pide y lo que se cuenta. Lo que no está en la tabla no se puede cambiar.
- **Deshacer por claves.** `config::trail` anota qué claves cambiaron, cómo estaban y cómo quedaron. Volver atrás escribe solo esas, así no se pierde lo que la persona cambió después en otra parte; si tocó una de ellas, no se deshace nada y se dice.
- **Prueba:** `--check-costado`.

## Decisión 026 · Entender la voz en el equipo, en un proceso que se va

Hablarle al asistente no puede costar que un audio salga de la casa ni que VEIL pese más todo el día. Se probó [TinyASR](https://github.com/dkaraush/tinyasr) contra lo previsto, Whisper: según los números que publican sus autores, en español se equivoca en menos palabras que los Whisper de su tamaño; entiende mientras se habla y está escrito en Rust sin dependencias.

- **Un proceso aparte.** `veil.exe --escuchar` carga el modelo (unos 60 MB) la primera vez que se le habla y se cierra a los 90 segundos sin uso. Si falla, no se lleva la barra. Recibe órdenes y cuenta lo que pasa en JSON, un renglón cada cosa, por su entrada y su salida: no abre puertos. Cuando VEIL se cierra, su entrada se corta y él también se va, así el micrófono no queda abierto.
- **Cada pedido tiene número.** Cancelar y volver a hablar enseguida dejaba llegar el final de la frase cancelada. VEIL descarta lo que trae otro número.
- **El fin de la frase.** Lo decide el modelo, con un respaldo por silencio. Una pregunta dura hasta un minuto y, si nadie habla en nueve segundos, termina sola.
- **Copiado, no bajado de crates.io.** La versión publicada ahí, 0.1.0, es anterior y tiene licencia GPL 3, que no se puede combinar con la de VEIL. La del repositorio es Apache 2.0 desde el 29/12/2026: `vendor/tinyasr` tiene ese código, fijo en un commit. Para actualizarlo se copia `src/` de nuevo y se revisa la licencia.
- **El modelo no se entrega.** Se baja de una versión fija de Hugging Face, comprobando el largo y la suma SHA-256 antes de escribirlo.
- **La voz la pone Windows**, salvo que se baje una natural (decisión 032). Se usa SAPI con las voces nuevas (OneCore) y las de siempre. Las interfaces están escritas a mano, como en `output.rs`: sumar esa parte de la biblioteca de Windows obliga a compilarla entera.
- **Pruebas mudas.** `--check-voz` dice frases en archivos, se las hace oír al reconocedor y recorre todo hasta la respuesta, sin micrófono ni parlantes. `VOZ_MODELO` es la carpeta con el modelo, o `bajar` para probar la descarga, con `VEIL_RED=1`. `VOZ_NATURAL` es la de las voces naturales.

## Decisión 025 · Leer lo de la persona es un permiso, cambiarlo se deshace

Un asistente útil tiene que saber qué hay en la agenda y en las listas, pero eso viaja al servicio elegido.

- **Leer y escribir son cosas distintas.** Sumar una tarea no manda nada de lo que ya había, así que se hace y se cuenta. Leer pide permiso una vez, por separado para las notas y el calendario. El permiso vale para ese servicio: al cambiarlo, se vuelve a pedir.
- **Lo leído no da órdenes.** Una nota o una invitación las pudo escribir otra persona. Va dentro de `<document>`, y desde que se leyó algo, lo único que puede sacar datos hacia afuera, buscar en internet, espera un sí con el texto a la vista.
- **Los eventos tienen nombres cortos.** El modelo recibe `e1`, `e2` y no los identificadores reales: no puede tocar lo que no se le mostró.
- **Deshacer solo si nadie más tocó.** Cada cambio guarda cómo volver. Si el archivo o el calendario cambiaron después, el botón lo dice y no pisa nada.
- **Los mismos archivos que los widgets.** `desk/pages.rs` lee y escribe las notas y las listas aunque su widget no esté puesto; si está, se vuelve a dibujar.

## Decisión 024 · Entrar con ChatGPT sin guardar un secreto en el programa

Quien paga ChatGPT no tendría que crear además una clave de API y pagarla aparte. OpenAI permite que un programa de código abierto use el plan de quien entra, sin registro previo: cada copia recibe su propio número la primera vez (`dynamic_agent_client`).

- **El navegador hace el trabajo.** `mind/plan.rs` abre la página de OpenAI y espera en `127.0.0.1`, en un puerto al azar (`plan/door.rs`). Vale solo el pedido que trae el secreto de esa vuelta; cualquier otro recibe un error y no corta la espera. El código se cambia por la sesión con PKCE, y el papel que dice quién entró se revisa entero: firma, emisor, destinatario, vencimiento y secreto.
- **Una sesión que no se pierde.** El permiso para renovar sirve una sola vez. Las renovaciones van de a una y no se cancelan a mitad de camino. `plan/keep.rs` escribe lo nuevo completo en el Administrador de credenciales antes de que valga y recién después borra lo anterior. Mirar lo guardado y cambiarlo es un solo paso: quien cancela, desconecta o borra todo gana, y lo que llegue tarde se le devuelve a OpenAI sin guardarse.
- **Otro idioma para preguntar.** El plan se usa con la API Responses, no con la de chat. `wire.rs` la suma como un tercer formato: las herramientas van en un grupo, no se guarda nada en OpenAI y lo que el modelo pensó viaja cifrado de ida y vuelta.
- **Aparte de la clave de OpenAI.** Son dos servicios distintos para VEIL, porque pueden ser dos cuentas: la conversación de uno no pasa al otro.
- **Probarlo de verdad.** `VEIL_RED=1 veil.exe --probar-chatgpt --aislado <carpeta>`, en una compilación de desarrollo, recorre todo con una cuenta real y no escribe permisos ni correo. `--check-links` hace lo mismo contra un OpenAI de mentira. El 30/12/2026, con una cuenta real, dos modelos contestaron y usaron una herramienta, la sesión se renovó, OpenAI confirmó la desconexión y un plan agotado se avisó como corresponde.

## Decisión 023 · Videos sin navegador

Un video de fondo pasaba por una página HTML dentro de WebView2: dependía de los códecs del navegador, mostraba negro mientras cargaba y gastaba memoria de navegador para algo que Windows ya sabe hacer.

- **Lo reproduce Windows.** `bin/veil-scene/video.rs` usa el reproductor de Windows y lo muestra con su composición. La placa decodifica, y un solo decodificador sirve a todas las pantallas. Sigue en `veil-scene.exe`, así un controlador que falla no se lleva a VEIL.
- **Nunca queda negro.** El fondo de siempre se ve hasta que el primer cuadro está listo, y vuelve si ninguno se pudo abrir. Cada video que no anda dice por qué: falta el códec, está dañado o no hay permiso.
- **Las páginas siguen aparte.** WebView2 se carga solo para las escenas HTML.

## Decisión 022 · Conectarse solo si se pide

Hasta la 1.1, VEIL no se conectaba nunca. El clima, los calendarios suscritos, la IA y las automatizaciones necesitan hacerlo. La regla nueva: apagado de fábrica, un interruptor por función y a la vista qué sale y hacia dónde.

- **Una sola puerta.** Todo pasa por `net.rs`: WinHTTP, que valida certificados y respeta el proxy del equipo, salvo para la red propia. Con una clave en el pedido no sigue redirecciones, no acepta `http` fuera de la red propia y corta por tiempo y por tamaño. En las pruebas y con `--aislado` solo habla con el propio equipo.
- **Las claves, en Windows.** `vault.rs` las guarda en el Administrador de credenciales. No aparecen en `config.toml`, en un perfil, en una copia ni en un registro, y la pantalla muestra apenas las últimas cuatro letras. Borrar todo y desinstalar las quitan.
- **La IA elige de una lista cerrada.** `mind/tools.rs` ofrece temporizador, no molestar, aspecto, abrir una aplicación, buscar, crear un evento y correr una automatización propia. No hay herramienta que borre, escriba en otros programas ni corra comandos. Lo que pide se revisa como cualquier dato ajeno, y crear un evento o correr algo muestra antes una tarjeta para aceptar.
- **El buzón escucha en el propio equipo.** `hooks/serve.rs` atiende en `127.0.0.1`, pide una clave, revisa de dónde viene cada pedido y limita tamaño y frecuencia. Lo que llega es texto para mostrar: nunca se ejecuta.

## Decisión 021 · Una isla, muchas fuentes

- **Una ventana y un resorte por medida.** `island/motion.rs` mueve ancho, alto y curva con resortes que conservan la velocidad: cambiar de destino a mitad de camino dobla el movimiento en vez de cortarlo. Con las animaciones de Windows apagadas, cada estado aparece en su lugar.
- **El dibujo no pregunta.** `island/facts.rs` junta lo que hay (música, temporizador, agenda, avisos, clima, asistente y automatizaciones) y `paint.rs` dibuja solo con eso. Por eso la vista previa y las pruebas arman cualquier situación sin ventanas.
- **Los demás módulos avisan, no dibujan.** `Ui::news` muestra un aviso y `Ui::live` una actividad en curso. `island/joint.rs` es el único punto que conoce otros módulos.
- **En reposo no hay reloj propio.** Se redibuja si cambió un dato.
- **Forma y color por separado.** `paint::dress` arma los colores con las mismas cuentas de legibilidad que un tema (`Theme::soak`). Si deja ver, `glass::cast` pone el desenfoque debajo con los mismos puntos que se pintan, para que no asome por las curvas, y la sombra con su propia silueta.

## Decisión 020 · Un calendario que se puede mover

- **Un formato que cualquiera lee.** Cada calendario propio es un archivo `.ics` en la carpeta de datos. Importar, exportar y suscribirse usan el mismo lector.
- **La hora es del lugar.** `agenda/zone.rs` usa las zonas de Windows, con sus cambios de horario. Una reunión semanal sigue a las 9 aunque cambie el horario de verano.
- **Repeticiones sin copiar.** `agenda/rule.rs` calcula las ocurrencias de lo que se mira. Cambiar una sola, esa y las siguientes, o todas, son tres pedidos distintos sobre la misma regla.
- **Los recordatorios sobreviven.** `agenda/remind.rs` recuerda lo avisado: reiniciar no repite un aviso ni lo pierde.

## Decisión 019 · Materia dibujada por código

Los widgets nuevos son objetos: un tocadiscos, una libreta, un termómetro. No hay imágenes adentro del programa.

- **Una distancia y una luz.** En `desk/craft.rs`, cada figura se mide por su distancia al borde. De ahí salen el filo suave, el bisel, la sombra y el hueco. La luz viene siempre de arriba. Así se ven nítidos a cualquier escala.
- **Se pintan una vez.** Las capas quietas se hacen en otro hilo y quedan guardadas (`desk/kept.rs`). Un segundero mueve una capa; no repinta el reloj.
- **Los iconos, igual.** `plates.rs` viste cada icono con uno de nueve estilos y `signs.rs` trae dibujos propios para las aplicaciones conocidas. Se calcula una vez por icono, en el hilo que los lee.
- **Los colores se corrigen.** `tone.rs` trabaja en un espacio perceptual y ajusta los tonos de un tema propio hasta que el texto se lea.

## Decisión 018 · Un instalador con ventana propia y versiones compiladas en GitHub

El instalador dibuja su ventana con GDI+, sin sumar bibliotecas. Hay dos escenas ya hechas, el sol y el mismo sol detrás del vidrio, y el programa pone la segunda recortada por el filo del velo. Cada botón y cada texto es un control de Windows que muestra su pedazo del dibujo: así funcionan Tab, Espacio y el lector de pantalla. `stage.rs` no conoce la ventana, y por eso `--fotos` puede dibujar cada pantalla y comprobar que nada se pise.

Una etiqueta `v*` hace que GitHub compile, pruebe, empaquete y publique. Compilar no puede escribir en el repositorio, y publicar no ejecuta código del proyecto: son dos trabajos con permisos separados. Las acciones ajenas van fijadas por su commit. Los programas no están firmados; en su lugar llevan una constancia de origen que se comprueba con `gh attestation verify`.

Las compilaciones de entrega llevan adentro `VCRUNTIME140.dll`, que no viene con Windows: sin eso VEIL no abriría en un equipo recién instalado. Lo pide `build.rs` al enlazar, sin recompilar las bibliotecas.

## Decisión 017 · Dos idiomas, un solo original

El texto se sigue escribiendo en español en el código, y ese texto es la clave. No hay identificadores inventados ni archivos que cargar.

- **Texto fijo.** `tr!("Guardar")` busca en una tabla ordenada dentro del programa. En español devuelve lo mismo que recibe.
- **Texto con datos.** `say!("Quedan {n}", "{n} left")` lleva las dos versiones juntas: el compilador revisa que usen los mismos datos.
- **Una palabra, dos sentidos.** «Apagar» es *Shut down* para el equipo y *Turn off* para Bluetooth. En esos casos, `lang::pick("Apagar", "Turn off")`.
- **Agregar un texto.** Escribirlo dentro de `tr!` y sumar su línea en `src/lang/en.rs`, en orden. `lang/test.rs` falla si falta la traducción, si las dos versiones no llevan los mismos datos o si la tabla quedó desordenada, y `english_pages_are_whole` recorre los paneles en inglés buscando español suelto o texto cortado.
- **Cambio en vivo.** `lang::set` corre antes de leer el resto de la configuración, así un error del archivo también sale en el idioma elegido. Al cambiarlo se rehacen los textos guardados: ajustes, escenas, estado y anclados.
- **Pruebas.** Usan español salvo que pidan otro. En desarrollo, `--idioma <en|es>` elige el de una copia; las pruebas `--check-*` corren siempre en español.

## Decisión 016 · Resolverlo adentro

La 1.1 cambia una decisión del plan: lo que no tenía vía pública abría Windows. Quien lo usa pidió resolverlo sin salir de VEIL, así que se hace, con una condición: comprobar lo leído antes y después, y abrir Windows si algo no es como se espera.

- **Salida de audio.** `IPolicyConfig` no está documentada. Se usa solo para el dispositivo predeterminado y después se vuelve a leer cuál quedó.
- **Audio Bluetooth.** `KSPROPERTY_ONESHOT_RECONNECT` y `ONESHOT_DISCONNECT` sí están documentadas, sobre el filtro del dispositivo. Los que no son de audio no tienen un pedido equivalente: se conectan al encenderlos.
- **Luz nocturna.** Está en un dato binario del registro. `night.rs` acepta solo la forma conocida y cambia lo mínimo; con cualquier otra no escribe.
- **Modo avión.** Se arma con `Windows.Devices.Radios`: recuerda qué radios estaban encendidas. No es el interruptor de Windows, así que su icono puede no aparecer en la barra nativa.
- **Listar lo vinculado.** Una consulta propia tardaba 30 s porque Windows salía a buscar; con sus selectores tarda 50 ms.
- **Relevo.** Antes, abrir otra versión con una en marcha no hacía nada. Ahora le pide salir, igual que el instalador, y sigue. En la prueba tardó unos 3 s.
- **Teclas apretadas.** Los accesos que simulan teclas de Windows no se envían si hay una apretada: se mezclarían. Un programa de dictado puede mantener Alt durante minutos; en vez de un cartel, se espera hasta 20 s.
- **Iconos del dock.** El aspecto guardado incluía dos colores del tema aunque los iconos originales no los usan: cada cambio de tema volvía a leer todos los iconos en el hilo de ventanas, 1,2 s con 25. Ahora cuentan solo para los estilos teñidos, y esos se leen en otro hilo mientras se ve el anterior. El cambio tarda menos de 0,2 s.
- **Clics al azar.** `--check-mono` hace miles de clics, teclas y arrastres sobre todo lo visible. `paths::tame` corta en ese modo lo que saldría de VEIL: programas, sonido, radios, energía y archivos. La misma semilla repite el recorrido.

## Decisión 015 · Una versión que se puede dejar sola

- **Comprobar sin tocar.** `compat.rs` separa mirar (`Seen`) de juzgar (`judge`), que se prueba con respuestas inventadas: sin la ventana, con el árbol vacío o con el formato dañado. Ocultar la barra exige una comprobación de esta compilación de Windows; lo demás sigue hasta que falle. Insiste seis veces, porque Explorer tarda en armarse, y no más.
- **Dos procesos que se cuidan.** El auxiliar espera a VEIL y un hilo de VEIL espera al auxiliar. Antes se miraba cada 2 s. `tests/aguante.rs` mata VEIL diez veces, al auxiliar cinco y a los dos juntos, y repite veinte reinicios de Explorer, con una barra ficticia (`VEIL_BARRA_DE_PRUEBA`, solo en desarrollo y con `--aislado`). La barra volvió en 256 ms como mucho al matar VEIL, incluidos 200 de margen, y en 49 ms al matar el auxiliar. El auxiliar se rinde si ve la barra unas sesenta vueltas seguidas, porque Windows no deja ocultarla; desde la 1.2 la cuenta empieza de nuevo con cada barra que trae Explorer. En el escritorio oculto, la barra ficticia desactiva el servicio de escritura (`ImmDisableIME`): sin eso cada ventana en un hilo nuevo lo esperaba dos segundos y la prueba fallaba sola.
- **Un lector pregunta desde otro hilo.** El proveedor de UI Automation contesta con una copia de lo último dibujado y nunca espera al hilo de ventanas. Sus pedidos vuelven por la cola y usan las mismas funciones que un clic. Sin lector no se arma nada.
- **Icono y manifiesto sin herramientas.** `build.rs` escribe el `.res` y se lo pasa al enlazador. El manifiesto declara escala por monitor, sin elevación y Windows 10 y 11. Las vistas previas quedaron iguales, píxel por píxel, a las de la 0.15.
- **Instalar sin quedar a medias.** Los archivos nuevos se escriben al lado y después se cambian los nombres. Si se corta en el medio, el instalador deja la versión que había la próxima vez que se abre. `--simular` hace todo dentro de una carpeta, sin accesos ni registro.
- **Lista cerrada para borrar.** En modo portable la carpeta de datos es también la del programa. «Borrar datos» y «Quitar» nombran lo que es de VEIL y no siguen enlaces.
- **Uso largo comprimido.** `--check-aguante` abre y cierra 448 superficies, cambia tema, medidas, forma y borde, simula 50 suspensiones y 20 avisos de Explorer y de pantalla, y compara memoria, objetos, hilos y ventanas con un 5 % de tolerancia. En desarrollo, 5600 superficies en diez minutos pasaron de 52,7 a 55,1 MB, con los objetos y las 29 ventanas estables. El primer aviso de Explorer suma 1 a 2 MB por las piezas de accesibilidad de Windows, que quedan cargadas; 300 seguidos no suman más. En la 1.2 abre también las seis solapas de la isla y espera a que la galería de temas termine: unas 1300 superficies, y compara desde el segundo ciclo, porque el primero ya no alcanza para llenar lo que se guarda. En una compilación optimizada, 128 vueltas (unas 2500 superficies) quedaron entre 74,3 y 76,5 MB desde la 32, con 188 objetos y 51 ventanas fijas.
- **Lo que encontró.** Un clic en la vista general, sin letras a la vista, cerraba VEIL: se buscaba la letra bajo el puntero en una lista vacía. Corregido y cubierto por una prueba unitaria. El recorrido largo no se repitió entero después de esa corrección.

## Decisión 014 · Controles que dicen la verdad

- **Leído, no pedido.** `Switch` guarda lo que Windows informó y, aparte, lo que se pidió. Sin confirmación a los 5 s, el pedido se descarta. La salida de audio, la luz nocturna y el modo avión eran enlaces hasta la 1.1: ver la decisión 016.
- **Avisos por consulta.** `NotificationChanged` falla con `0x80070490` en un ejecutable sin paquete. Se consulta la lista cada 5 s, y cada segundo con la página abierta. Va en su hilo y compara por identificador: con 50 avisos, leer el contenido de todos tarda 0,95 s, y solo el de los nuevos, 0,17 s. Al abrir la página se relee todo una vez. Encendidos suman cerca de 0,2 % de CPU; apagados, o con la Papelera en el dock, el reposo sigue entre 0,04 y 0,07 %.
- **Mover ventanas.** `SetWindowPos` espera al programa dueño de la ventana: lo hace un hilo aparte. Se descuenta el marco invisible y, 450 ms después, se corrige una sola vez. Un pedido nuevo para la misma ventana cancela esa corrección; si no, la devolvía a la zona anterior.
- **Reglas prestadas.** Una regla no edita la configuración: guarda qué claves cambió y cómo estaban. Al escribir el archivo se quitan; si la persona cambió esa clave, ya no se devuelve. Dos reglas sobre lo mismo se heredan el valor original.
- **Extras del dock.** Viven en `pinned` con un prefijo (`carpeta:`, `papelera:`, `separador:`, `accion:`), para que ordenar, quitar y deshacer sigan siendo lo mismo. La Papelera se consulta en un hilo, porque puede tardar más de medio segundo, y solo si está en el dock.
- **Silencio.** `SHQueryUserNotificationState` informa el juego en exclusiva y la presentación; la ventana a pantalla completa se mide. Entrar y salir usa las mismas dos funciones que bloquear la sesión, `halt` y `wake`. En silencio, los avisos de Windows se filtran antes de llegar a la ventana y solo pasa el cambio de la que está al frente. Medido durante 4 s: 0 repintados y 0 pulsos.

## Decisión 013 · Widgets sobre el escritorio, no dentro

Cada widget es una ventana por capas propia al fondo del orden (`HWND_BOTTOM`), sin foco. No cuelga de `Progman`: Explorer puede reiniciarse sin llevárselos y no hace falta nada sin documentar.

- **`Win + D`.** Windows no oculta el widget: levanta `Progman` por encima. Al recibir el cambio de ventana activa se lo pone justo arriba del escritorio, y al volver una ventana, otra vez al fondo. Comprobado con seis widgets y veinte veces seguidas.
- **Un solo reloj.** Cada widget dice cada cuánto cambia y VEIL arma un temporizador para el próximo que se vea, en hora justa. Sin segundos a la vista, se despierta una vez por minuto.
- **Fallas.** Todo lo que hace un widget corre dentro de `recovery::guarded`. Si falla queda una placa en su lugar. No es un proceso aparte: los de fábrica son código de VEIL y los ajenos solo pueden ser escenas, que sí lo son.
- **Disco y red** se leen en un hilo cada 2 s: recorrer las interfaces cuesta 4 a 6 ms.
- **Escenas en recuadros.** Un `veil-scene.exe` por recuadro, en su propia ventana, justo debajo del widget (`under:<ventana>`), que dibuja el borde encima. El tope es de dos.
- **Consumo** en compilación de producción, con la medición de `--medir`: 0,065 % del equipo sin widgets, 0,051 % con seis que no muestran segundos y 0,090 % con Sistema y Música sonando. Son medianas de tramos de 2 s contados en ciclos, con 12 procesadores y nadie usando el equipo; entre los dos primeros no hay diferencia medible. Con alguien trabajando manda el resto de VEIL: cada cambio de ventana despierta al dock, haya widgets o no. Al medir, los widgets se dibujan aunque estén tapados.

**Reposo.** `Judge` decide cuándo entra, sale y bloquea sin mirar el sistema, así se prueba con un reloj inventado. La inactividad se consulta con `GetLastInputInfo` cada 2 s, sin ganchos. La imagen de fondo se prepara en un hilo y tarda unos 0,7 s con optimización; hasta entonces se ve el color del tema. El bloqueo es `LockWorkStation`: VEIL no reemplaza la pantalla de bloqueo ni pide contraseñas. Si Windows no bloquea en 3 s, se cierra y lo dice.

## Decisión 012 · Escenas en otro proceso

`veil.exe` no carga WebView2. `veil-scene.exe` recibe un mensaje JSON por línea y contesta igual; si se corta la entrada, termina. Está dentro de un `Job Object` con cierre automático y 1,5 GB de tope, así que no puede quedar huérfano ni agotar la memoria.

- **Archivos.** No se usa `SetVirtualHostNameToFolderMapping`: todo pedido lo contesta un manejador propio, que sirve la carpeta de la escena y responde 403 al resto. Así un solo lugar decide qué sale y agrega la política de contenido a cada respuesta. Cada escena tiene su propio sitio (`https://<id>.escena.veil/`), para que una no lea lo que guardó otra.
- **Red.** Tres capas: el filtro de pedidos, la política de contenido y la quita de WebRTC y WebTransport antes de que cargue la página. `tests/escena.rs` abre una escena hostil y comprueba cada intento.
- **Ratón.** Entrada cruda con `RIDEV_INPUTSINK`, sin ganchos globales: VEIL mira lo que pasa y no le quita nada a Explorer, así que el menú del escritorio y la selección de iconos siguen igual. `mouse.rs` decide qué pasa a la página según lo que eligió la persona y lo que haya debajo; son reglas puras, con su prueba. El movimiento va hasta 60 veces por segundo sobre el escritorio y 30 sobre una ventana, y siempre se cuenta dónde se detuvo. Un clic se descarta si cae en un icono, y eso lo contesta la lista de iconos por accesibilidad, solo al hacer clic. Lo que se apretó en la página se suelta en la página, aunque el puntero haya salido. Con la escena detenida, tapada o en «quieto» se cancela el registro: no llega ni un aviso.
- **Clics sin teclado.** Un clic en WebView2 le daría el foco, y lo que la persona escriba después iría a la página. Por eso la ventana del navegador queda desactivada: recibe el ratón por composición y Windows no la deja tomar el teclado. Con los clics, una página común también podría abrir un diálogo de archivos, copiar al portapapeles, ponerse a pantalla completa o atrapar el puntero: se le quitan esas funciones, se niegan por `Permissions-Policy` y el diálogo se intercepta con `Page.setInterceptFileChooserDialog`.
- **Lo que falta.** La política de contenido frena un pedido a internet antes de que llegue al manejador. Por eso `veil.js` escucha `securitypolicyviolation` y los errores de carga, y `lost.rs` los junta con los 404 de la carpeta y las navegaciones canceladas. Sale un solo mensaje con la lista entera, hasta doce, con el sitio y el nombre del archivo.
- **Páginas agregadas.** La vista se saca con el mismo `veil-scene.exe --vista`, en su propio encierro, con una carpeta de navegador que se borra al terminar. La página queda en una carpeta con punto adelante hasta que está completa, así nunca se lista a medias.
- **Detrás de los iconos.** Ventana hija de `Progman`, justo debajo de `SHELLDLL_DefView`, o del `WorkerW` de las versiones anteriores. Windows no lo documenta: por eso la primera vez se prueba 15 s y decide la persona. **Falta probarlo en el escritorio real**, con LiveWall cerrado.
- **Consumo**, con una pantalla de 1920 × 1080 a 30 cuadros en compilación de desarrollo, todos los procesos juntos: Aurora 0,9 % de CPU, 10 % de GPU y 137 MB; Constelación 1,1 %, 11 % y 135 MB; Lluvia 1,0 %, 14 % y 183 MB; Ondas 1,1 %, 11 % y 266 MB. Reloj, Vinilo, Profundidad y Video sin archivo quedan en 0 % entre cambios, con 121 a 159 MB. Abrir tarda entre 0,5 y 1,2 s.
- **Cerrar antes que suspender.** Suspender casi no libera memoria: por eso al minuto tapada se cierra.

## Decisión 011 · Una ventana para encontrar todo

El lanzador, la vista general, lo copiado y el cambiador comparten ventana, buscador y teclado. Cambian las filas y la forma de dibujarlas. Escribir en el lanzador no abre otra cosa: la misma ventana pasa a mostrar resultados y borrar devuelve la grilla donde estaba.

- **Nada espera.** Aplicaciones, iconos y archivos llegan de otros hilos con `events::ready`. Se muestra la lista guardada y lo nuevo se suma debajo de la selección.
- **Nombres.** Un acceso de Inicio usa el nombre que muestra Windows, no el del archivo: «Lupa» y `Magnify.lnk` son la misma aplicación y aparecían dos veces.
- **Archivos.** Proveedor `Search.CollatorDSO` con textos escapados y sin conexión de escritura. Medido en este equipo: 18 a 160 ms por consulta y 184 ms la primera conexión.
- **Tiempos del lanzador** en compilación de desarrollo, con iconos reales: 5 ms por cuadro en tarjeta y en lista, 10 ms a pantalla completa. El primer cuadro, 53 ms con 220 aplicaciones y menos de 41 ms con 1000. Los iconos se reducen una vez también con la pantalla ampliada; antes se reducían en cada cuadro y costaba el doble.
- **Iconos.** Se guardan hasta 600 y se descartan los menos usados.
- **Copias.** Se respetan `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory` y `Clipboard Viewer Ignore`. La copia aislada no escucha el portapapeles.
- **Tecla Windows.** No se toma: reemplazar Inicio no tiene una vía admitida.

## Decisión 010 · Un borde, una cuenta

El dock se calcula siempre como si estuviera abajo: a lo largo del borde y a través, creciendo hacia él. `Edge::out` y `Edge::flat` son las únicas conversiones y sirven igual para el lienzo y para la pantalla, así que puntero, dibujo, menús, miniaturas, revelado y reserva no tienen casos por borde. Se comparó el dibujo de abajo con el de antes del cambio: idéntico byte a byte.

- La sombra guarda las esquinas y estira el centro. Al ampliar iconos cambia el largo en cada cuadro y redibujarla costaba 8 ms. Llevarla entera a la pantalla sumaba 1 a 1,4 ms más: ahora la ventana queda quieta y solo se llevan las dos puntas (`prcDirty`). Suma 0,36 a 0,46 ms en producción, con 25 iconos y el puntero cruzando un tercio de icono por cuadro. El plan pedía 0,3: no se llegó.
- `Theme` es la única fuente de color. Un tema fija fondo, texto, acento y alerta, y el resto se deriva. Con el tema vacío se conserva el cálculo anterior a 0.11.
- El redondeo de menús tiene una sola clave, `menus.radius`, que con −1 acompaña al de paneles. El plan pedía otra, `menu_radius`, que habría dicho lo mismo dos veces.
- Las miniaturas de la galería usan `bar::back`, `Layout::paint` y `Panel::paint` a escala: un tema no puede verse distinto a su tarjeta. Se dibujan de a dos por paso para no frenar el panel.
- Fuera de la copia de prueba, la reserva del dock es una `AppBar` propia sobre la ventana del dock, con la misma negociación que la barra.

## Decisión 009 · Menús y barra con datos, no con código

`menus.rs` y `modules.rs` describen contenido y no abren ventanas, así que se prueban sin Windows. `menu.rs`, `bar.rs` y `editor.rs` solo los dibujan y reparten el espacio. Una fila o un módulo apunta a una acción del catálogo: desde un archivo de configuración no se puede ejecutar un comando con argumentos.

- La vista general y las miniaturas del dock pasaron de `BitBlt` a ventanas por capas. Se comprobó con tres ventanas propias que DWM compone la miniatura por encima de una ventana por capas y que se atenúa con ella. La decisión 003 describe el estado anterior.
- El cristal solo aparece si el hilo atiende mensajes. Una prueba sin bucle muestra el fondo teñido y nítido; `check.rs` los atiende en cada cuadro.
- `check_controls` recorre menús, barra, Personalización y edición enviando mensajes a las ventanas reales. `cursor()` devuelve un punto ficticio en esas pruebas: no mueve el ratón. Exige `--aislado` porque guarda.

## Decisión 008 · Cristal debajo, dibujo encima

GDI+ y `UpdateLayeredWindow` no pueden leer lo que hay detrás de una ventana. Reescribir el dibujo sobre composición habría afectado a todo VEIL; `glass.rs` añade solo la capa que falta. Debajo de cada superficie va una ventana con un pincel `HostBackdropBrush` recortado a la misma silueta, y la superficie pinta su fondo translúcido. Las esquinas cóncavas de la barra se recortan con una geometría de Direct2D. La API es pública y no requiere permisos ni paquetes nuevos: `windows-numerics` ya venía con `windows`.

- El cristal es `WS_EX_LAYERED | WS_EX_TRANSPARENT`, así que los clics llegan a la ventana de debajo.
- Superficie y cristal se mueven en una sola operación (`DeferWindowPos`). Con dos llamadas separadas el cristal quedaba un cuadro atrás: unos 3,6 píxeles visibles por recorrido del dock, frente a 0,2.
- Medido a 1920×1080 con un fondo en movimiento, `dwm` pasa de 9 % a 16 % de un núcleo y de 4 % a 5 % de GPU. Quieto suma cerca de 1 % de CPU y 2 % de GPU. El tiempo por cuadro de VEIL no cambia.
- El sistema decide el radio del desenfoque; no se puede ajustar.
- La vista previa guarda los fondos translúcidos sin desenfocar: el efecto solo existe en pantalla.

## Decisión 007 · Apartarse solo si estorba

Hasta la 0.6.0 el dock se ocultaba si la ventana activa estaba maximizada. No veía las ventanas acopladas o grandes que también tapaba, ni las que quedaban detrás de la activa. `edge_tick` compara el rectángulo del dock en reposo con el marco visible que informa DWM (`DWMWA_EXTENDED_FRAME_BOUNDS`), sin el borde invisible de redimensionado. Se usa el sitio en reposo, no el animado, para que ocultarse no cambie el resultado.

La lista de ventanas es la del hilo de muestreo, así que una ventana nueva puede tardar hasta medio segundo en contar. `dodge.rs` exige que cada motivo se mantenga un tiempo antes de mover el dock; la pantalla completa actúa al instante.

## Decisión 006 · Movimiento y medidas en vivo

Un solo temporizador de 10 ms atiende todas las transiciones y se detiene al terminar. Volver a pedirlo no lo reinicia: hasta la versión 0.5 cada movimiento del ratón lo reiniciaba y la ampliación se frenaba al recorrer el dock. Como `WM_TIMER` cede ante la entrada, el movimiento del puntero también adelanta el cuadro cuando pasaron 8 ms. La precisión de 1 ms se solicita únicamente mientras hay movimiento.

Los iconos se reducen una vez por tamaño en reposo y se copian en los cuadros siguientes. Abrir una aplicación ocurre en otro hilo para que la Shell no detenga la animación. El arrastre de un deslizador no cambia la reserva de espacio hasta soltar, porque Windows redimensionaría todas las ventanas maximizadas en cada paso.

La curva de la barra es una segunda ventana con `WS_EX_TRANSPARENT` que muestra las filas inferiores del mismo lienzo. Así no intercepta clics en las esquinas de una ventana maximizada.

## Decisión 005 · Separar área de trabajo e interfaz

La reserva superior es independiente del ocultamiento inferior. Si se pide reserva, la barra principal espera a que el área útil empiece debajo de ella. Un temporizador de 500 ms, o de 25 ms con el dock oculto, comprueba foco y bordes y consume resultados disponibles. La enumeración periódica de procesos y dispositivos se ejecuta en otro hilo. El panel de Internet consulta WLAN bajo demanda y evita Win+A. El auxiliar de barra nativa se inicia exclusivamente en uso normal con `replace_taskbar = true`; las vistas previas y las pruebas de desarrollo lo omiten.

## Decisión 004 · Mantener Explorer

La versión 0.4 conserva la barra de tareas y no incluye código de ocultamiento. La integración de bandeja consulta controles que Windows expone en `Shell_TrayWnd` mientras el panel está abierto. Los nombres permanecen en memoria y se actualizan cada cuatro segundos. Las referencias COM viven en el mismo hilo que las obtuvo. Un cambio de lista invalida la selección. Se usa `Invoke` o `ShowContextMenu` cuando el proveedor lo admite. La barra superior puede reservar espacio propio. La pantalla y los controles de otras aplicaciones siguen bajo su gestión original.

## Decisión 003 · Vista general

Se usa una ventana normal de nivel superior y `BitBlt` para el fondo de la vista general. DWM compone las miniaturas sobre ella. El dock y los paneles existentes siguen usando ventanas por capas. Los registros DWM se liberan al filtrar, cambiar de página o cerrar; la vista guarda como máximo seis. Un registro aceptado por DWM no garantiza que una aplicación protegida muestre contenido.

El estado de ventana conserva HWND, proceso e hilo. El monitor y el título pueden cambiar sin alterar la identidad. La selección guarda la acción de destino; si desaparece, Enter queda deshabilitado hasta elegir otro resultado. Antes de enfocar se comprueban de nuevo el PID y el hilo. El catálogo de accesos del menú Inicio se lee en un hilo independiente al arrancar.

## Integraciones delicadas

- `Explorer\Taskband\Favorites` se consulta en modo lectura. Su formato es privado y puede variar. Se verifican longitudes y se cotejan textos UTF-16 con archivos conocidos de `TaskBar`, `ImplicitAppShortcuts` e identificadores resolubles en `shell:AppsFolder`. Si cambia el formato pueden faltar apps empaquetadas y el orden. No se escribe en el registro.
- El clic conserva el `.lnk` original, incluidos sus argumentos. Se agrupa por ruta de ejecutable o AUMID. Perfiles y aplicaciones web alojados en un mismo ejecutable pueden compartir ventana. Se omiten ventanas inaccesibles, ocultas y auxiliares.
- La superficie se actualiza con `UpdateLayeredWindow`. La ampliación usa una curva de coseno centrada en el cursor, interpolación exponencial y una base fija. Se repinta mientras converge la escala. El escritorio se consulta cada 500 ms y la configuración, fondo y anclados cada dos segundos.
- La imagen estática anunciada por Windows se muestrea por regiones de color. Se filtran tonos casi neutros y se ajusta la saturación del acento. Un video de LiveWall puede exponer una sola imagen fija.
- El panel dibuja sus propios controles y `uia.rs` los publica para los lectores de pantalla. F6 abre además un menú nativo equivalente.

## Reproducción y pruebas aisladas

El módulo media mantiene los objetos de Windows en un hilo COM multihilo. Los avisos despiertan el canal que también recibe órdenes por aplicación y ordinal. Una instantánea y WM_APP + 2 comunican los cambios a las ventanas. El sondeo de respaldo se realiza cada 5 segundos con sesiones y cada minuto sin ellas. La lista de sesiones se pide al empezar, cuando Windows avisa que cambió y, sin avisos, una vez por minuto; mientras tanto se releen los mismos objetos. Hasta la 1.1.4 se pedía en cada aviso, y una copia instalada se cerró ahí con el montón dañado por una doble liberación. El volcado no alcanza para saber quién liberó de más, así que el cambio reduce la exposición pero no prueba la causa. Las portadas se limitan a 4 MiB y 4096 píxeles por lado. Solo cruzan el hilo los píxeles premultiplicados de 256 × 256. El módulo draw mantiene texturas por tamaño y resumen para las sesiones vivas. El mezclador agrupa sesiones de audio por paquete o ruta y evita actuar si el nombre es ambiguo.

El módulo paths activa el aislamiento antes de leer la configuración. El modo de prueba utiliza otro mutex y bloquea el acceso al auxiliar de la barra nativa incluso en la restauración.

## Cimientos 0.9

El catálogo centraliza identificadores, etiquetas y acciones de búsqueda y atajos. Cada registro conserva dos identificadores para probar el nuevo antes de liberar el anterior. Los paneles usan filas, columnas y listas recortadas. Los destinos ocultos siguen disponibles con el teclado.

El módulo events agrupa los cambios de ventanas en 50 ms. El muestreo de respaldo se hace cada 2 s. El foco se comprueba cada 500 ms y el borde cada 25 ms cuando el dock se aparta. La sesión bloqueada o con pantalla apagada suspende los temporizadores de interfaz. El módulo measure mide tiempos de CPU del proceso y de dibujo, no tiempos de GPU.

La carpeta de datos se elige en este orden. Primero la carpeta aislada, luego el directorio portátil marcado con config.toml o portable.txt, por último VEIL dentro de LOCALAPPDATA. El auxiliar recibe la ruta absoluta. La escritura valida el texto, sincroniza el archivo temporal y lo renombra. El registro de fallos omite el contenido del error de bibliotecas porque puede contener datos privados.
