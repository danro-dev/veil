# Guía de VEIL

Todo lo que podés hacer, con sus gestos y atajos. Si algo falla, empezá por la [Ayuda](AYUDA.md).

[Uso](#uso) · [Lanzador y buscador](#lanzador-y-buscador) · [Personalización](#personalización) · [Calendario](#calendario) · [Isla](#isla) · [Clima, asistente y conexiones](#clima-asistente-y-conexiones) · [Fondos y escenas](#fondos-y-escenas) · [Widgets y vista de reposo](#widgets-y-vista-de-reposo) · [Controles, espacios y reglas](#controles-espacios-y-reglas) · [Barra superior y recuperación de Windows](#barra-superior-y-recuperación-de-windows)

## Uso

**Ctrl + Alt + O** abre la vista general en el monitor de la ventana activa, incluso con el dock oculto. Escribí directamente para combinar ventanas, aplicaciones y acciones. «Cambiar a» enfoca una ventana existente y «Abrir» inicia el acceso directo.

**Ctrl + Alt + F6** entra con el teclado en la barra y, otra vez, en el dock. Flechas para moverte, Enter para usar, la tecla Menú para las opciones y Esc para volver. La barra, el dock, los menús, los paneles y los widgets dicen su nombre y su estado a Narrador.

**Música** aparece en la barra cuando una aplicación publica una reproducción en Windows. Pulsá la portada para ver los controles disponibles y los tiempos para saltar diez segundos. La rueda sobre la canción ajusta el volumen de esa aplicación. Elegí Automático, Siempre o Nunca en el logo → Música. En automático se ocultan los videos que ya estaban pausados al abrir VEIL.

| Gesto | Resultado |
|---|---|
| Clic en el logo / clic derecho | Lanzador / menú con Personalización, búsqueda, tareas de Windows, energía y salida |
| Clic derecho en los extremos o el separador del dock | Menú del dock, con tamaño de iconos |
| Clic derecho en un hueco de la barra | Menú de la barra: alto, forma, módulos y Editar barra |
| Ctrl+rueda sobre el dock / Mayús+rueda | Tamaño de los iconos / subir o bajar el dock |
| Ctrl+rueda sobre la barra superior / Mayús+rueda | Alto de la barra / tamaño de sus iconos |
| Clic en Buscar | Vista general |
| Clic en el reloj / clic derecho | Calendario / segundos, formato, fecha, segunda zona (se busca por país, ciudad o «+2»), temporizador y mantener despierto |
| Ctrl+K en cualquier panel | Buscar entre las acciones de VEIL |
| Clic en una aplicación | Abrir, minimizar, enfocar o alternar entre sus ventanas |
| Clic derecho en una aplicación | Ventanas abiertas, recientes, nueva ventana, carpeta, monitor, anclado y cerrar |
| Mayús+clic o clic central | Pedir otra instancia; la aplicación decide si la admite |
| Ctrl+Mayús+clic | Solicitar apertura como administrador con el verbo de Windows `runas` |
| Ctrl+clic | Recorrer ventanas agrupadas |
| Mantener el puntero sobre una aplicación | Miniaturas del grupo. Rueda para paginar, × para solicitar cierre |
| F6 en un panel o la vista general | Abrir menú nativo con nombres de acciones y resultados |
| Arrastrar entre anclados | Reordenar solo en VEIL |
| Rueda sobre el dock | Recorrer iconos cuando no caben |
| Tab / Mayús+Tab | Cambiar de categoría en el buscador |
| → o Ctrl+Enter sobre un resultado | Más acciones: administrador, carpeta, fijar, copiar ruta, cerrar o mover de pantalla |
| Flechas, rueda, Re Pág / Av Pág | Recorrer resultados o páginas de seis miniaturas |
| Enter / Esc | Confirmar / cancelar y volver a la ventana de origen |
| Borrar la consulta | Volver a la selección anterior si sigue disponible |

## Lanzador y buscador

El **clic en el logo** abre el lanzador con todas las aplicaciones instaladas, las fijadas y las que más usás. Escribí en cualquier momento para buscar; al borrar volvés a la misma ficha. Soltá una aplicación sobre otra para hacer una carpeta, o en el dock para fijarla. `Alt` con una letra salta a ella. Si preferís que el logo abra la vista general o Personalización, cambialo en **Personalización → Buscador**, junto con el estilo, las columnas y el tamaño.

El buscador entiende iniciales (`vsc`), letras salteadas y errores de tipeo (`spotfi`), y ordena por lo que más abrís. Un signo adelante cambia lo que hace:

| Escribís | Resultado |
|---|---|
| `=200 + 10 %`, `=5 km a mi` | Cuentas y conversiones. Enter copia |
| `>` | Acciones de VEIL y de Windows |
| `/informe`, `//texto` | Archivos por nombre o por contenido, con el índice de Windows |
| `@` | Ventanas por pantalla, con miniatura |
| `:corazón` | Emojis y símbolos |
| `?` | Buscar en la web, recién cuando confirmás |

**Portapapeles** y **cambiador de ventanas** vienen apagados. El primero guarda en memoria los últimos 50 textos que copiás, omite lo que las aplicaciones marcan como privado y se borra al bloquear la sesión o salir. El segundo usa `Alt + Espacio` sostenido. `Win + V` y `Alt + Tab` siguen siendo de Windows.

Para grabar una combinación, abrí el logo → Atajos y pulsá Grabar. Usá Ctrl o Alt con una letra, número, F1–F24, una flecha o un signo. Mayús es opcional. Esc cancela. Ctrl+Alt+/ muestra las combinaciones vigentes. La tabla [hotkeys] admite identificadores del catálogo y conserva la combinación anterior si Windows rechaza el cambio.

Los ajustes se guardan en `config.toml`, con copias en la carpeta `copias`. Si el archivo se daña, abrí Personalización para revisar el error o recuperar la última copia válida. En Avanzado podés revisar el diagnóstico antes de copiarlo. El modo seguro se activa al segundo fallo en un minuto y el tercero detiene el reinicio automático.

Para medir durante un minuto usá el argumento --medir 60 --aislado target/prueba. El informe medicion.toml contiene CPU, memoria privada, recursos gráficos y tiempos de dibujo. Los percentiles se incluyen solo si hubo muestras. Mientras mide, los widgets se dibujan aunque los tape una ventana, para contar el peor caso.

## Personalización

**Logo → clic derecho → Personalización**, o el engranaje de la barra, abre dieciséis secciones y un buscador. Escribí «cristal», «bordes» o «reloj» y Enter te lleva al ajuste. Los deslizadores muestran el cambio mientras los arrastrás y guardan al soltar; **Esc** cancela. Los botones − y + dan pasos exactos y la rueda también funciona sobre cada deslizador.

Personalización es una ventana como las demás. Arrastrala por arriba, estirala desde un borde, minimizala o ampliala con doble clic en el título. Figura en el dock como **VEIL** y en la barra de Windows, queda abierta mientras usás otra cosa y vuelve al lugar y al tamaño en que la dejaste. Si la hacés angosta, la lista de secciones pasa a iconos. Con ella al frente, el engranaje la minimiza.

Un punto marca lo que cambiaste; pulsalo para volver al valor de fábrica. **Ctrl+Z** deshace y **Ctrl+Y** rehace los últimos 20 cambios.

- **Inicio**: una vista de tu escritorio como está ahora, accesos a lo que más se cambia, idioma y perfiles. VEIL viene en inglés y cambia a español sin reiniciar. **Impulso**, **Cristal**, **Concentración** y **Táctil** cambian todo de una vez sin tocar anclados ni atajos. Podés guardar el tuyo con nombre y cambiarlo desde el clic derecho del logo.
- **Apariencia**: veintiséis temas, de vidrio, suaves, claros y oscuros. Pasá el puntero para probar uno y hacé clic para elegirlo; **Sorprendeme** arma una combinación y se puede deshacer. **Duplicar y editar** copia el tema y te deja cambiar sus colores viéndolos en el acto. En **Material** elegís el cristal, su brillo y cuánto se avivan los colores de atrás; en **Iconos**, el estilo, la forma y el color de las placas, y en **Icono y nombre** lo cambiás para una sola aplicación. Un tema puede traer un adorno: moños, corazones, pétalos, estrellas o destellos. Hay ajustes de modo claro u oscuro, a mano, como Windows o por horario, de bordes, sombra y letra. **Exportar tema** crea un archivo `.veiltema` para compartir; al importar uno ves el antes y el después.
- **Dock**: tamaños rápidos, medidas que se mueven juntas, borde de la pantalla, alineación, reserva de lugar y el icono y nombre de cada aplicación. Pulsá el número de una medida para escribirlo. Con distancia 0 el dock toca el borde.
- **Barra**: forma **Curva**, **Flotante** o **Recta**, alto, tamaño de iconos, curva y módulos. La curva abraza las esquinas de la pantalla y deja pasar los clics a la ventana que tiene debajo.
- **Menús**: densidad, encabezado, botones rápidos, realce de la fila señalada, color de los iconos, atajos, espera del submenú y el contenido de cada uno. Pulsá una fila para ocultarla, arrastrala para moverla o agregá un programa propio.
- **Widgets**: agregarlos, moverlos, sus opciones y la vista de reposo.
- **Isla**, **Calendario y clima** y **Conexiones** tienen su propia explicación más abajo.
- **Controles**: mosaicos, indicador de volumen y brillo, espacios de trabajo, avisos, esquinas activas, juegos y reglas.
- **Privacidad**: qué lee VEIL, un interruptor para cada cosa, **Apagar todo** y **Borrar datos**. Lo guardado queda en tu carpeta. De fábrica VEIL solo usa internet para saber si salió otra versión. El clima, los calendarios suscritos, el asistente y las conexiones lo usan si los encendés, y las descargas del reconocedor de voz y de las voces naturales, si las pedís.
- **Música**, **Buscador**, **Atajos** y **Pantallas** reúnen el resto. En **Avanzado** están **Actualizar VEIL solo**, que se puede apagar, abrir VEIL con Windows, la bienvenida, el diagnóstico y **Acerca de VEIL**.

**Editar barra** permite arrastrar los módulos entre izquierda, centro y derecha. Los que sueltes afuera quedan disponibles, junto a segunda hora, CPU y memoria, separador, espacio y texto fijo. Con teclado: flechas para elegir, Alt y flechas para mover, Supr para quitar y Enter para guardar.

- **Expulsar USB** muestra tus pendrives, discos y tarjetas, cada uno con su botón **Expulsar**. Cuando dice «Ya lo podés sacar», desconectalo. Si está en uso, te dice qué programa lo usa: cerralo y tocá **Reintentar**. Clic derecho abre la configuración USB.
- **Procesos** abre los iconos ocultos de Windows. Hacé clic o doble clic en un icono para abrir la aplicación, según cómo funcione. Con clic derecho sobre el icono podés elegir **Mostrar** o **Salir** si la aplicación lo ofrece. El clic derecho sobre **Procesos** abre la lista de procesos sin ventana principal visible, con PID, memoria residente, **Actualizar** y acceso al Administrador de tareas.

**Fondos** se abre en la misma ventana que Personalización.

**Desenfocar el fondo** difumina en vivo lo que hay detrás del dock, la barra y los paneles. **Tinte del cristal** decide cuánto color lleva encima: menos tinte deja ver más y resta contraste al texto. Si Windows tiene apagados los **Efectos de transparencia**, ahorra batería o usa contraste alto, los fondos son opacos y en Dock aparece **Opacidad** en su lugar.

**Medidas originales** restablece los tamaños sin tocar colores ni anclados. Las animaciones se apagan desde Apariencia y también cuando Windows tiene desactivados los efectos de animación.

## Calendario

Tocá la hora de la barra para ver el mes. Tocá un día para ver sus eventos y **Agrandar** para abrir la página completa, con mes, semana y agenda.

**Escribir un evento.** Arriba a la derecha escribí como hablás: «Dentista mañana 15:30 una hora en Pocitos», «Gym lunes y miércoles 7am», «Cumple de Ana 12 de marzo». Mientras escribís se ve lo que VEIL entendió; con Enter queda guardado. También podés hacer doble clic en un día, o arrastrar en la semana. Lo mismo funciona desde el buscador.

**Teclado:** flechas para cambiar de día, `T` hoy, `N` nuevo, `Q` frase rápida, `M`, `S` y `A` para Mes, Semana y Agenda, `Supr` para borrar y `Ctrl + Z` para deshacer.

**Ver tu calendario de Google, Outlook o iCloud.** En **Personalización → Calendario y clima → Suscribirse a uno**, pegá la dirección secreta en formato iCal. En Google está en la configuración del calendario, en «Integrar el calendario». Se mira, no se cambia, y se actualiza cada 15 minutos.

**Tus eventos son tuyos.** Quedan en tu equipo, en la carpeta de datos, en archivos `.ics` que abre cualquier calendario.

## Isla

La pieza negra de arriba, en el centro, muestra lo que está pasando: la canción, el temporizador, tu próxima reunión o una tarea que otro programa tiene en marcha. Cuando llega algo, crece, lo dice y se vuelve a achicar.

Pasá el puntero para asomarla y hacé clic, o `Ctrl + Alt + I`, para abrirla. **Esc** la cierra. Adentro hay seis solapas:

- **Ahora**: música, temporizador, próximo evento, clima y botones rápidos.
- **Avisos**: lo que llegó, agrupado, con **No molestar** por un rato o con horario.
- **Agenda**: lo que viene, con el botón para unirte a la reunión.
- **Asistente**: preguntá sin cambiar de ventana.
- **Conexiones**: corré tus automatizaciones y mirá cómo les fue.
- **Estante**: soltá archivos ahí para tenerlos a mano y arrastralos después a donde los necesites. No se copian ni se mueven.

En **Personalización → Isla** elegís si va pegada al borde o separada, su color, el tamaño, qué muestra, qué avisa y si se esconde cuando no hay nada. Ahí mismo se apaga.

El color puede ser **Negra**, **Como la barra**, que copia su tono y su transparencia, o **Cristal**. Con Negra y con Cristal, **Opacidad de la isla** decide cuánto se ve lo de atrás. Si una letra dejara de leerse, VEIL usa un poco más de color que el pedido.

## Clima, asistente y conexiones

Las tres cosas vienen apagadas, porque usan internet. Cada una dice qué manda antes de encenderla.

### Clima

En **Personalización → Calendario y clima** escribí tu ciudad y elegila. El clima aparece en la barra, en la isla y en su widget; con un clic se abre la página con las próximas horas y la semana. Podés pedir que avise antes de que llueva. VEIL no averigua dónde estás: usa solo la ciudad que elegiste.

### Asistente

**Al lado de la casita.** El icono del asistente abre su panel a la izquierda, de alto completo, y otro clic lo cierra. Con el alfiler de arriba queda abierto mientras trabajás en otra ventana; si hay algo a pantalla completa, se corre y vuelve después. En **Personalización → Conexiones → Dónde se abre** podés pasarlo a la derecha o al medio. Clic derecho en el icono lleva a sus ajustes. Si no lo querés en la barra, sacalo desde **Editar barra**.

**Con tu plan de ChatGPT, sin una clave.** Pulsá **Continuar con ChatGPT**, entrá con tu cuenta en la página de OpenAI y aceptá. VEIL no ve tu contraseña. Hace falta ChatGPT Plus o Pro, y lo que preguntes gasta del mismo uso que ChatGPT: **Ver uso** muestra cuánto queda. [Cómo funciona y cómo se desconecta](CONEXIONES.md#chatgpt-con-tu-plan).

**Gratis, con OpenRouter.** Pulsá **Empezar gratis con OpenRouter**, entrá en su página y aceptá. Son hasta 50 pedidos por día con los modelos gratis, sin copiar ninguna clave. [Qué pasa con lo que escribís](CONEXIONES.md#openrouter-con-modelos-gratis).

**Con otro servicio.** También sirve tu clave de Claude, OpenAI o NVIDIA, cualquier dirección que hable como OpenAI, o un modelo en tu equipo con Ollama, sin internet. Se elige en **Personalización → Conexiones**. La clave y la sesión quedan en el Administrador de credenciales de Windows y nunca en los archivos de VEIL.

**Vel y Tul.** Un robot y un gato. El que elijas vive en la barra y te atiende en su panel: saluda, escucha, piensa y festeja. Hacele un clic. Se cambia en **Personalización → Conexiones → Quién te atiende**, donde también están el logo y un icono quieto.

**La conversación.** Las respuestas traen tablas, código con colores y fórmulas. Tocá el nombre del modelo, arriba, para cambiarlo. Con el lápiz cambiás una pregunta; con las flechas pedís otra respuesta, también de otro modelo. Pegá una imagen o arrastrala para preguntar por ella. El reloj de arriba abre las conversaciones anteriores, si elegís guardarlas.

**Algo para ver.** «Haceme una calculadora de propinas», «un gráfico con estos números», «un fondo con estrellas que sigan al ratón». Escribe una página: **Ver** la abre en su ventana y **Usar como fondo** la pone en tu escritorio.

Preguntale lo que quieras o pedile cosas: «poné 25 minutos», «no molestar hasta las 5», «poné un tema rosa». Antes de cambiar tu calendario o correr una automatización te muestra qué va a hacer y espera tu sí. No manda mensajes y no corre comandos.

**Cómo se ve VEIL.** «Poné iconos de cristal y un dock más grande», «el acento en naranja», «la isla transparente», «las letras un poco más grandes». Cambia el tema, los colores, los iconos, el dock, la barra, la isla y los tamaños en el momento. **Deshacer**, o decirle «deshacé eso», deja todo como estaba.

**Tus notas y tareas.** «Anotá leche y pan», «tachá el pan», «guardá una nota con lo que hablamos», «¿qué me falta hacer?». Escribe en las mismas notas y listas de los widgets, y puede poner el widget en el escritorio si no lo tenés.

**Tu calendario.** «¿Qué tengo el viernes?», «agendá a Laura el martes a las 10 y avisame media hora antes», «pasá el dentista a las 5», «cancelá el gimnasio de esta semana». Si algo se pisa, te lo dice antes. Los calendarios suscritos solo se leen.

**Internet.** «¿Cuánto mide la torre Eiffel?», «buscá qué trae la última versión de Windows». La respuesta marca de dónde salió cada dato, y abajo están las fuentes para abrirlas. Con ChatGPT, Claude u OpenAI busca el servicio; con Ollama u otra dirección, le pregunta a Wikipedia. [Qué manda y cuánto cuesta](CONEXIONES.md#buscar-en-internet-y-mirar-el-equipo).

**Tu computadora.** «¿Por qué está lenta?», «¿cuánto espacio me queda?», «¿qué está usando más memoria?». Lee la memoria, los discos, la batería, la red y los programas abiertos. Solo mira: no cierra programas ni cambia nada.

- **Leer pide permiso la primera vez**, por separado para las notas, el calendario, el equipo e internet, porque lo que lea viaja al servicio que elegiste. Se apaga en **Personalización → Conexiones**.
- **Deshacer** queda al lado de cada cosa que cambió.

**Hablarle.** Pulsá el micrófono, en la página o en la isla, o `Ctrl + Alt + H`. Vas viendo lo que entiende y se manda solo al terminar; **Esc** lo descarta. La primera vez VEIL ofrece descargar el reconocedor, 34 MB, y desde ahí funciona sin internet, en español, inglés, italiano y portugués. [Qué oye y qué no](CONEXIONES.md#hablarle-al-asistente).

**Que te conteste en voz.** Viene apagado: encendé **Contestar en voz cuando le hablás**. En **Quién te contesta** elegís la voz, con un botón para escuchar cada una: las de Windows o, si las bajás, diez [voces naturales](CONEXIONES.md#voces-naturales) que también funcionan sin internet. Podés pedir que vuelva a escuchar al terminar, para seguir la charla sin tocar nada. El parlante debajo de cada respuesta la lee cuando quieras.

### Conexiones

- **Que otros programas te avisen.** Encendé el buzón y copiá la receta de **Claude Code**, **Codex**, **n8n**, **PowerShell** o **curl**. El aviso llega a la isla. Solo escucha a programas de este equipo que tengan tu ficha.
- **Correr tus automatizaciones.** Pegá la dirección de un webhook de n8n, Make, Zapier o el que uses. Después lo corrés desde la isla, el buscador, un atajo, un menú, el dock o una regla.
- **Mirar tus flujos de n8n.** Con la dirección y una clave de tu n8n ves cuáles terminaron y cuáles fallaron. [n8n paso a paso y lo que entiende el buzón](CONEXIONES.md).
- **Avisos en el equipo desde cualquier lado.** Suscribite a un tema de ntfy. Elegí un nombre difícil de adivinar: cualquiera que lo sepa puede leerlo.

## Fondos y escenas

**Personalización → Apariencia → Fondos**, el icono de imagen de los paneles, o «fondos» en el buscador.

- **Imágenes.** Agregá tus carpetas: VEIL solo las lee. Al tocar una imagen, el dock y los paneles toman sus colores para que veas cómo queda; el escritorio cambia recién con **Aplicar**. Podés elegir la pantalla, el ajuste, desenfocarla u oscurecerla.
- **Videos.** Agregá una carpeta o un archivo MP4, M4V, MOV, MKV o WebM. Tocá uno para dejarlo puesto o pulsá **Pasar todos** y elegí cada cuánto cambia. Podés ajustarlo, oscurecerlo, desenfocarlo y darle volumen. Si alguno no se puede ver, VEIL lo salta y te dice por qué. Necesitan a VEIL abierto.
- **Presentación.** Elegí una carpeta de fotos, los minutos y el orden, y pulsá **Empezar**. Windows las alterna incluso al cerrar VEIL. También podés programar hasta cuatro imágenes según la hora.
- **Volver al que tenía** recupera el fondo anterior al primer cambio.
- **Escenas.** Veinte fondos animados que reaccionan al puntero, a la música, a la hora o al tema. Cada uno muestra qué recibe y cuánto consume, y tiene sus opciones. **En una ventana** lo muestra sin tocar el escritorio. Los de VEIL quedan encendidos al elegirlos. Los que agregás se prueban 15 segundos la primera vez y se quitan solos si no confirmás.
  - **Con tu hora:** Cerezo en flor, Cielo vivo, Mar abierto y Refugio en la nieve cambian durante el día. En «Momento» o «Cielo» podés dejar fijo el que más te guste.
  - **Con tu música:** Neón y Velo de letras.
  - **Con el puntero:** Galaxia, Luciérnagas, Seda y Vidrio líquido.
- **Un HTML tuyo o bajado.** En Escenas, **Agregar un HTML** acepta un archivo o una carpeta, también los de Lively Wallpaper. Después, en cada escena:
  - **Interactivo** tiene tres lugares: quieto, sigue al ratón, o con clics y rueda. Los clics llegan solo desde el escritorio vacío; los iconos, los widgets y las ventanas siguen igual. El clic derecho le llega a la página y también abre el menú de Windows.
  - **Mirar también sobre las ventanas** hace que un ojo, por ejemplo, te siga mirando mientras trabajás. La página sabe dónde está el puntero y nada más.
  - **Lo que le falta** aparece si la página pide un archivo de internet, que las escenas no tienen. Dice cuál es, para que lo bajes y lo guardes en su carpeta.

Las escenas se detienen cuando una ventana las tapa y se cierran con juegos, la sesión bloqueada o al ahorrar energía. No tienen red ni reciben el teclado. Si ya usás LiveWall u otro programa de fondos animados, cerralo antes. [Cómo hacer la tuya](ESCENAS.md).

## Widgets y vista de reposo

El calendario de la barra toma las preferencias del primer widget Calendario. El engranaje abre sus opciones o, si todavía no tenés uno, la galería de widgets.

Cada icono muestra una descripción al pasar el puntero. En las opciones de Calendario podés elegir el primer día de la semana, mostrar el año, los nombres y los días de meses vecinos, destacar fines de semana, cambiar la marca de hoy y ajustar el tamaño de los números.

**Personalización → Widgets**, o clic derecho en el logo → **Widgets**. Tocá el que quieras y aparece en el escritorio. Hay veintitrés, en cuatro estantes:

- **Tiempo**: reloj, calendario, cuenta atrás, relojes del mundo, luna y pomodoro.
- **El día**: notas, tareas, clima, agenda y hábito.
- **El equipo**: sistema, batería, accesos, botones, volumen y papelera.
- **Por gusto**: música, fotos, escena, frase del día, mascota y adornos.

Muchos tienen forma de objeto: un tocadiscos, un reloj de pared, un papel adhesivo, un temporizador de cocina. En sus opciones elegís el diseño, el material y el color, con una vista previa; **Plano** vuelve al recuadro simple. Con **Mover y ordenar** los acomodás: movelos con el ratón o las flechas y cambiá el tamaño desde la esquina. Al arrastrar uno, una línea marca cuándo queda justo en el medio de la pantalla. Clic derecho en uno para sus opciones.

Los widgets quedan debajo de tus ventanas y siguen a la vista con `Win + D`. Las notas y las tareas son archivos de texto en la carpeta `notas`: quitar el widget no las borra.

**Vista de reposo**: la hora, la música y lo que elijas, a pantalla completa. Abrila desde el clic derecho en el logo o hacé que entre sola después de unos minutos sin uso; de fábrica no entra sola. Se cierra con una tecla, un clic o al mover el ratón. No protege tu sesión: si querés que al volver Windows pida la contraseña, dejá **Bloqueo** en «Al volver». También puede ser tu protector de pantalla: VEIL prepara el archivo y lo elegís vos en el panel de Windows.

## Controles, espacios y reglas

Clic derecho en el sonido de la barra → **Controles**, o buscá «controles»: Wi-Fi, Bluetooth, luz nocturna, modo avión, modo oscuro, volumen y brillo de verdad. El cuerpo de cada mosaico cambia el estado y la flecha abre el detalle. Los que llevan **↗** abren Windows. **Mezclador** muestra el volumen de cada aplicación.

- **Bluetooth.** La flecha del mosaico muestra tus dispositivos. **Conectar** y **Desconectar** sirven para los de audio; los demás se conectan solos al encenderlos. **Buscar nuevos** encuentra los nuevos: si piden un número, compará que sea el mismo en los dos.
- **Salida y micrófono.** Elegí por dónde suena y por dónde te escuchan, desde su mosaico o desde el mezclador.
- **Espacios de trabajo.** Acomodá tus ventanas, **Guardar como espacio**, y después un botón las abre y las ubica igual. No guarda títulos ni documentos. **Deshacer** devuelve cada ventana a su lugar. En la misma página hay mitades, tercios, cuartos y principal con pila.
- **Reglas.** «Cuando pase esto, hacé aquello»: de noche, un perfil; con poca batería, sin dock. Hay cuatro de ejemplo, apagadas. Al terminar vuelve lo de antes, y lo que cambies a mano gana.
- **Avisos.** Los de Windows, juntos y por aplicación. Vienen apagados; VEIL no los guarda ni muestra globos propios.
- **Carpetas, Papelera, separadores y acciones** en el dock: clic derecho en su fondo → **Agregar al dock**. Una carpeta se abre ahí mismo, con lo más nuevo primero.
- **Temporizador**, **pomodoro** y **mantener despierto**: clic derecho en el reloj. Lo que esté en marcha se ve bajo la hora.
- **Cuentagotas** y **nota rápida**: desde el buscador, o con el atajo que les asignes.
- **Esquinas activas**: elegí qué hace cada una en **Personalización → Controles**.
- **Juegos y presentaciones.** A pantalla completa VEIL se oculta y deja de dibujar. Podés elegir aplicaciones que también lo activen en ventana.

`Ctrl + Alt` con flechas para acomodar ventanas viene apagado, porque VS Code y los editores de JetBrains usan esas teclas. Windows sigue mostrando su propio indicador de volumen: no se puede apagar.

## Barra superior y recuperación de Windows

La barra superior va de borde a borde. Mide 22 unidades de alto, que se multiplican por la escala del monitor: 28 píxeles al 125 %. Dejá **Reservar espacio** encendido para que las aplicaciones maximizadas queden debajo. Con **Logo → Dock → Ocultar si lo tapan**, el dock se aparta solo cuando una ventana ocupa su sitio, esté maximizada o no, y vuelve al quedar libre. Para verlo antes, llevá el puntero al borde inferior y dejalo ahí un instante.

- **Centro**: cada icono corresponde a una ventana. Dejá el puntero encima para ver su título. Clic para activarla. Clic derecho para ver todas. El reloj abre el calendario.
- **Derecha**: red abre el panel Wi-Fi de VEIL. Para redes guardadas se puede solicitar conexión mediante Windows. Las nuevas usan Configuración. Windows puede exigir permiso de ubicación para listar redes. Clic en el volumen abre Controles; la rueda encima lo cambia, y el clic derecho trae **Silencio**, el mezclador y la salida. Clic en la batería abre su menú: mantener despierto, energía y ahorro. El engranaje abre Ajustes; clic derecho muestra el escritorio.
- **Logo → Barra → Ocultar barra Windows** (`replace_taskbar`, apagado en la plantilla portable): mientras VEIL está abierto, un segundo proceso del mismo ejecutable guarda el estado anterior en `veil.taskbar.state`, solicita autoocultamiento y oculta las barras de tareas. Explorer sigue funcionando. La opción también afecta a pantallas secundarias. Si no puede, lo intenta a los 2, 10 y 60 segundos y cada vez que Explorer vuelve a empezar; después lo cuenta en Avanzado. Un fallo nunca cambia la opción.
- **Recuperación**: `Ctrl + Alt + Mayús + T`, **Logo → Barra → Volver a mostrarla** o `Restaurar barra.cmd`. Si ambos procesos terminaron, ejecutá el archivo desde la misma carpeta antes de borrar el estado. Si otro programa usa ese atajo, VEIL toma `Ctrl + Alt + Mayús + B`. Con VEIL activo, la recuperación desactiva la preferencia. Al salir normalmente se restaura la barra y se conserva la preferencia para el siguiente inicio.
- **Bandeja** depende de los controles que expone Explorer. Si están ocultos, el panel ofrece accesos locales y una opción para recuperar los iconos de terceros. [Cobertura y límites](desarrollo/BARRA-WINDOWS.md).
- Buscá «reservar», «agrupar», «alineación», «segundos», «táctil» o «pantallas» en la vista general para cambiar esos ajustes. Las opciones de reserva y múltiples pantallas son experimentales y se inician apagadas.

En el primer inicio se crea `config.toml` con la plantilla incorporada de `config.example.toml`. Los cambios del panel se guardan en `config.toml` y reemplazan sus comentarios. Es un archivo local excluido de Git: puede contener rutas personales. La barra superior es opcional.
