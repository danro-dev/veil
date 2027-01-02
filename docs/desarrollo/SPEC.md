# VEIL 1.3 · Contrato de uso

**Condición de uso:** ocultamiento de la barra nativa opcional y reversible. [Funciones y pruebas de aceptación](BARRA-WINDOWS.md).

## Componentes

1. **Dock.** Una instancia por sesión: abrir la misma versión muestra el dock 5 s y abre Personalización, salvo que la abra la tarea de inicio, y abrir otra le pide salir a la anterior y ocupa su lugar. Centrado por defecto en el monitor elegido. Ocultar en pantalla completa si la ventana activa detectada coincide con los límites del monitor. Con `auto_hide`, se aparta cuando una ventana visible de cualquier aplicación ocupa el sitio del dock en reposo durante 220 ms, y vuelve 100 ms después de quedar libre. No cuentan las minimizadas, las de otro escritorio virtual, las capas que dejan pasar los clics ni un roce de 4 unidades. El puntero lo recupera al quedarse 100 ms en su borde, o 450 ms con un botón pulsado o si del otro lado sigue otra pantalla. Permanece mientras se usa: puntero encima, miniaturas, reordenado, su panel o Personalización.
   - `dock_edge` lo lleva abajo, a la izquierda, a la derecha o arriba. Arriba solo mientras no haya barra superior; con ella vuelve abajo. Los iconos no giran, la hora va en dos líneas y nombres, menús y miniaturas salen hacia el centro.
   - Con `dock_reserve` las ventanas maximizadas le dejan lugar. No reserva si se oculta solo ni en la copia de prueba. El lugar no cambia al abrir aplicaciones.
2. **Anclados.** Leer los accesos de Windows en orden, aplicar las preferencias locales y sumar las aplicaciones abiertas. Al pasar el puntero se muestra el nombre. Un punto significa una ventana, una línea corta varias y la línea de acento marca la activa.
3. **Ajustes.** Cristal, Material y Minimal; claro, oscuro, como Windows o por horario; color del fondo, hasta cinco colores sacados de él, cinco de fábrica o uno propio. Los botones guardan al pulsarlos. Los deslizadores aplican la medida durante el arrastre y guardan al soltar; Esc o perder el foco devuelve el valor guardado. Ante un error durante la edición conservar los últimos valores válidos y marcar el logo. Si hay un error al iniciar, usar la última copia válida o la plantilla y marcar el logo. Desde Personalización se puede revisar el error, editar el archivo, recuperar la copia o empezar de nuevo.
   - **Ventana.** Personalización y Fondos comparten una ventana de Windows: se mueve, se estira, se minimiza, se amplía y se acomoda como cualquiera. Figura en la barra de Windows, en `Alt+Tab` y en el dock como «VEIL», con el icono del programa. Convive con los paneles: abrir el volumen no la cierra, y un clic en ella cierra el panel. Esc no la cierra.
   - La primera vez mide 892 × 688 unidades, en el centro de la pantalla desde donde se pidió. Después vuelve a su lugar, su tamaño y si estaba ampliada, guardados en `ventana.toml`. Si esa pantalla ya no está, se abre entera en otra.
   - Con menos de 892 unidades de ancho, las secciones quedan en iconos con su nombre al pasar el puntero. La letra no se achica hasta 748 × 560, y los ajustes no pasan de 900 de ancho: lo que sobra queda a los lados.
   - El engranaje de la barra la trae al frente y, si ya está al frente, la minimiza. Editar el escritorio la minimiza y la devuelve al terminar.
   - Las secciones van a la izquierda, con un buscador que salta al ajuste y lo marca un segundo. Escribir en cualquier momento busca.
   - Un punto marca cada ajuste distinto del valor de fábrica; pulsarlo lo devuelve. Cada sección se puede restablecer entera.
   - `Ctrl+Z` y `Ctrl+Y` recorren hasta 20 cambios. Tras restablecer se ofrece Deshacer durante 6 s. Editar el archivo por fuera vacía esa lista.
   - Un ajuste que no se puede usar dice por qué en su misma fila.
   - El número de cada medida se puede escribir pulsándolo. Fuera del rango queda en el extremo.
   - **Apariencia** tiene cinco pestañas: Temas, Colores, Material, Iconos y Letra. El buscador salta a la pestaña de cada ajuste; «Restablecer esta sección» restablece solo la que se ve.
   - **Temas.** Veintiséis de fábrica y los propios, en estantes: Todos, Cristal, Suaves, Oscuros, Claros y Tuyos. En Claros y Oscuros se ve y se prueba esa versión. Cada tarjeta muestra la barra, un panel y el dock con sus iconos, dibujados con el mismo código que los de verdad. Pasar el puntero por una lo muestra en todo VEIL; pulsarla lo guarda; irse lo devuelve. Un tema puede traer material, degradado, segundo color, iconos, adorno y letra. Todo el texto se lee a 4,5:1 o más en cualquier punta del degradado, con la luz del material encima y una ventana blanca o negra detrás. Si el tinte pedido no alcanza, se usa el que alcanza.
   - **Sorprendeme** combina otro tema, un acento y unos iconos que le quedan bien, y ofrece deshacer.
   - **Duplicar y editar.** Copia el tema de fábrica o el diseño a medida y abre sus colores: fondo, texto, acento, segundo color y alerta, con tono, intensidad y luz, el código y diez ideas que combinan. Cada cambio se ve en el acto en todo VEIL. Salir guarda; **Descartar cambios** vuelve a lo guardado. El degradado acompaña al fondo y el texto se corre lo justo para leerse.
   - **Material.** Plano, Cristal, Cristal líquido y Escarcha. Elegir uno pone su tinte, su brillo y su saturación, que después se retocan. Con contraste alto no se usa ninguno.
   - **Adorno.** Pétalos, moños, corazones, estrellas o destellos junto al título de cada panel y en las dos puntas del dock. Lo trae el tema o se elige. Con contraste alto no se dibuja.
   - **Compartir.** Exportar escribe un `.veiltema` sin anclados, pantallas ni rutas, con el material, los iconos y el adorno. Los temas exportados antes de esta versión se siguen leyendo: lo que no traen queda como esté. Importar admite hasta 64 KB, rechaza cualquier clave que no sea de aspecto, muestra antes y después con la lista de diferencias y no aplica nada hasta aceptar.
   - **Perfiles.** Impulso, Cristal, Concentración, Táctil y los propios. Cambian aspecto, medidas, módulos y comportamiento; conservan anclados, orden, atajos, pantallas, iconos, nombres y la barra de Windows. Al cambiar se nombra lo que se modificó.
   - **Iconos y nombres.** Cada aplicación admite un PNG, JPG, BMP o ICO y un nombre. VEIL guarda una copia de 256 píxeles en `iconos/` y no recuerda la ruta original. Sin archivo vuelve el de Windows. Hay nueve estilos (`original`, degradado, cristal, pastel, arcilla, neón, contorno, con placa y un color), seis formas y color propio, del tema o de acento. VEIL dibuja signos propios para las aplicaciones comunes; se pueden apagar.
   - **Tamaños rápidos.** 28, 39, 52 y 68 ajustan icono, separación, redondeo y relleno. Si hay más iconos que lugar, primero ceden la separación y el relleno, y la fila lo explica. Con `link_sizes`, mover el tamaño arrastra a los otros en proporción.
4. **Búsqueda unificada.** Combinar ventanas, aplicaciones instaladas, acciones, ajustes, archivos y cuentas. Tab cambia la categoría. Si desaparece la selección, exigir otra selección explícita para confirmar.
   - **Orden.** Palabra completa, comienzo, iniciales, letras salteadas y un error de tipeo, en ese orden. Lo que más abrís sube, con la mitad de peso cada 14 días. Sin distinguir mayúsculas ni acentos. Las letras que coinciden se marcan.
   - **Prefijos.** `=` calcula y convierte medidas, `>` acciones, `/` archivos y `//` su contenido, `@` ventanas por pantalla con su miniatura, `:` emojis y `?` la web. Nada de lo escrito se ejecuta como comando.
   - **Archivos.** Consulta de solo lectura al índice de Windows, en otro hilo y 120 ms después de la última tecla. Las carpetas excluidas no aparecen. Pasados 300 ms dice «Buscando archivos…» sin mover lo que ya está.
   - **Web.** Solo sale del equipo lo que confirmás en una fila de búsqueda web. No hay sugerencias en línea.
   - **Más acciones.** →, `Ctrl+Enter`, la tecla de menú o el clic derecho abren el menú de la fila. `Supr` pide el cierre normal de una ventana o quita una copia.
   - **Portapapeles.** Apagado de fábrica. Guarda hasta 50 textos en memoria y los borra al salir y al bloquear. Omite lo que una aplicación marca como privado y los programas excluidos. Se puede pausar diez minutos, fijar y borrar.
   - **Cambiador.** `Alt+Espacio` sostenido, apagado de fábrica: empieza en la ventana anterior y cambia al soltar Alt. Si otra aplicación usa la combinación, Personalización lo dice. Nunca toma `Alt+Tab` ni la tecla Windows.
5. **Vista general.** Ctrl+Alt+O, Buscar en la barra o en el menú del logo. Seis tarjetas por página, agrupadas por pantalla tras la ventana de origen. DWM cuando se admite, iconos para minimizadas o sin miniatura. Esc intenta restaurar la ventana anterior. Si Windows deniega el foco inicial, se ofrece activar la vista con un clic durante seis segundos. La cuadrícula no reproduce la geometría del escritorio ni cambia de espacio virtual.
   - **Lanzador.** Clic en el logo, un atajo que le asignes o el menú del logo. Fijadas, usadas últimamente y todas, en tarjeta, pantalla completa o lista. Escribir busca y borrar vuelve a la misma ficha. Flechas, Inicio, Fin, Re Pág, Av Pág y `Alt` con una letra. Soltar una aplicación sobre otra crea una carpeta y pide el nombre; soltarla en el dock la fija. Suspender y Apagar piden una segunda pulsación en 4 s.
   - La lista de aplicaciones se guarda y se muestra al instante mientras se actualiza en otro hilo. Se renueva al instalar o quitar algo.
6. **Controles y accesos.** Mosaicos de radios, aspecto, avisos, temporizador y accesos; deslizadores de volumen y de brillo por pantalla. VEIL enumera redes al abrir o actualizar el panel. Windows administra las claves y la configuración avanzada.
   - El cuerpo del mosaico cambia el estado y la flecha abre el detalle. El interruptor muestra lo que Windows dice, no lo pedido: queda en curso y, si a los 5 s no cambió, vuelve y lo explica.
   - Apagar Wi-Fi o Bluetooth con algo en uso pide confirmación. Lo que el equipo no tiene no se dibuja.
   - **Modo avión** apaga y vuelve a encender las radios que estaban encendidas. Con red o algo conectado pide confirmación.
   - **Luz nocturna** cambia el estado guardado por Windows. Si el formato no es el conocido no se escribe nada y el mosaico abre Windows.
   - **Bluetooth.** Lista los dispositivos vinculados, con batería si Windows la publica. Conecta y desconecta los de audio; busca durante 40 s, vincula comparando el número y olvida con confirmación. Se lee solo con la página abierta y no se guarda.
   - **Salida y micrófono.** La página elige el dispositivo predeterminado. Si Windows no lo acepta, vuelve al que estaba y lo dice.
   - Transmitir, pantalla y energía llevan ↗ y abren Windows. No se simula un interruptor.
   - «Editar controles» cambia orden, tamaño y cuáles se ven, con ratón o teclado.
   - **Mezclador.** Una fila por aplicación que suena, con nivel, silencio y medidor. El medidor corre solo con la página abierta.
7. **Barra superior.** De borde a borde, con alto configurable y reservado por defecto. En la forma curva, las esquinas inferiores cuelgan sobre las ventanas sin recibir clics. Los iconos se centran por su trazo visible y el texto por la altura de las cifras, con un píxel de diferencia como máximo. Inicio, Buscar, Sistema, aplicación activa, multimedia, ventanas, reloj, idioma, conectividad, volumen, energía, bandeja y ajustes. Los paneles de la barra se abren debajo del control en su monitor. El centro muestra hasta nueve ventanas; la vista general permite encontrar las demás.
   - `sonido` abre Controles con un clic y los cierra con otro. Nada silencia sin que se pida: está en el clic derecho, en Controles y como acción para quien la elija. La rueda cambia el volumen.
   - `bateria` abre y cierra con un clic su propio menú, el mismo del clic derecho.
   - `usb` abre **Expulsar dispositivos**; el clic derecho, la configuración de USB. La página lista pendrives, discos externos y tarjetas, con su nombre, sus letras y el espacio libre, y un botón por cada uno. Nunca ofrece el disco de Windows ni los internos. No abre ninguna ventana de Windows.
   - Expulsar prueba tres veces. Si está en uso, nombra los programas que Windows anotó y ofrece **Reintentar**; nunca lo fuerza ni cierra nada. El que salió queda como «Ya lo podés sacar» hasta que se desconecta. En un lector del equipo sale solo la tarjeta. Cerrar la página no corta lo que se está sacando: avisa al terminar.
   - Los dispositivos se leen solo con la página abierta y no se guardan.
   - `procesos` abre bajo la barra el desplegable nativo de iconos ocultos de Explorer. Cada aplicación gestiona los clics y su menú. Si no está disponible, se abre Bandeja. El clic derecho en el módulo toma una muestra local de los procesos de la sesión sin ventana principal visible, con ejecutable, PID, memoria residente y acceso al Administrador de tareas. No se guarda la lista.
   - Cada control es un módulo de la izquierda, el centro o la derecha. Además de los de fábrica hay segunda hora, CPU y memoria, separador, espacio y texto fijo.
   - Si no entran, se ocultan por prioridad sin superponerse. Un identificador desconocido se conserva en el archivo.
   - «Editar barra» permite arrastrarlos entre zonas o sacarlos a la bandeja de disponibles. Con teclado: flechas para elegir, Alt y flechas para mover, Supr para quitar, Enter para guardar, Esc para cancelar.
   - Cada módulo puede cambiar lo que hacen el clic, el clic derecho, el central y la rueda, solo con acciones del catálogo.
   - Cada pantalla puede tener su propia lista.
8. **Grupos.** Miniaturas tras 460 ms, hasta cuatro por página. Clic activa; × solicita cierre mediante WM_CLOSE. Cierre colectivo con confirmación. En arrastre OLE, solicitar foco tras mantener el elemento sobre una app abierta, sin aceptar ni leer el contenido.
9. **Paneles.** El botón que abrió un panel lo cierra, igual que un clic en un lugar vacío de la barra. Tab, Mayús+Tab, flechas, Enter, Espacio y Esc. F6 abre un menú nativo con lo mismo. Calendario mensual con rueda, anterior, siguiente y hoy. Los controles de volumen usan el dispositivo multimedia predeterminado.
10. **Movimiento.** Entrada de 170 ms y salida de 110 ms para el dock; entrada para paneles, vista general y ayudas, que se cierran sin espera. Una transición interrumpida continúa desde su posición. Las aplicaciones nuevas crecen en su sitio y la que se abre rebota una vez. El cambio de tema se funde en 170 ms. Con `motion = false`, o con las animaciones de Windows desactivadas, todo cambia de inmediato. En pantalla completa el dock desaparece sin transición.
11. **Desenfoque.** Con `blur`, el dock, la barra superior y los paneles muestran desenfocado lo que tienen detrás, con su misma silueta y el tinte de `tint`. Los paneles suman la mitad del tinte que falta hasta el fondo opaco, porque llevan texto pequeño. Con el tinte por defecto, el texto principal de la barra y el secundario de los paneles mantienen al menos 4,5:1 sobre una ventana blanca o negra; con el mínimo, 3:1. El cristal no recibe clics. Menús, vista general, miniaturas y ayudas lo llevan con el tinte de los paneles; las miniaturas de DWM quedan por encima. Fondo opaco si Windows apaga la transparencia, activa el ahorro de energía o el contraste alto, o si la composición falla; se comprueba cada dos segundos.
   - **Bordes y sombra.** Un solo contorno, con grosor, intensidad y color, para dock, barra, paneles, menús y miniaturas. La sombra va en una ventana aparte que deja pasar los clics y no pinta detrás de la silueta, para no ensuciar el cristal. La barra curva no lleva sombra. Con contraste alto: borde de 2 píxeles del sistema y sin sombra.
   - **Texto.** `text_scale` se multiplica por el tamaño de texto de Windows y agranda el panel o el menú entero. Si no entra en su ventana, Personalización se desplaza antes de achicar la letra.
12. **Música.** Prioridad para la sesión elegida, la que empezó a sonar más recientemente y la actual de Windows. La tarjeta conserva la sesión al cambiar la reproducción en otra aplicación. Si desaparece muestra «Nada en reproducción» tres segundos. Los botones dependen de las capacidades publicadas. El avance se confirma al soltar, Esc cancela. El volumen corresponde a la aplicación y la rueda lo cambia en pasos del 2 %. Títulos, artistas y portadas permanecen en memoria.
13. **Menús.** Propios de VEIL para aplicación, fondo del dock, logo, barra, música, sonido, reloj, red, batería y carga del equipo. Salen junto al control pulsado, dentro de su monitor y sin tapar el dock.
   - `head` pone arriba qué se está tocando: el icono y las ventanas de la aplicación, la portada de lo que suena, la red o la carga de la batería. No recibe clics ni foco.
   - `quick` junta en botones las acciones más usadas de cada menú. Son filas del mismo menú: ocultar una la quita también de los botones, y sin `quick` vuelven a la lista.
   - `mark` elige el realce de la fila señalada (`soft`, `accent`, `line`) y `tint` colorea los iconos con el acento.
   - Acomodar mueve una sola ventana a una mitad, un cuarto o el centro. «Siempre encima» vale hasta que se cierra la ventana y VEIL no lo guarda.
   - Flechas, Inicio, Fin, Enter, Esc y la primera letra de cada fila. Se cierran al perder el foco o al cerrarse la aplicación.
   - El menú del fondo del dock se abre con clic derecho en los extremos o en el separador.
   - Cerrar todas, reiniciar y apagar piden confirmación en la misma fila durante 4 s.
   - `Ctrl + K` desde cualquier panel busca entre las acciones de VEIL.
   - Los recientes llegan de Windows en otro hilo, hasta ocho, y nunca mueven la fila señalada. Se respeta la preferencia de Windows que los apaga.
   - Se pueden ocultar, reordenar y sumar filas propias que abren un programa, sin argumentos. «Personalizar este menú…» está siempre.
14. **Ayudas y estados.** Realce de 90 ms al pasar el puntero y un tono más al pulsar. Todo botón de panel o barra que solo tenga icono muestra su nombre y su atajo a los 320 ms. Los objetivos de los paneles miden al menos 32 unidades de alto, también con densidad compacta, y 44 con `touch`.
15. **Fondos.** Página de 880 × 680 con Imágenes, Videos, Escenas y Presentación. VEIL lee la imagen de cada pantalla al abrirla y no la cambia hasta «Aplicar».
   - Elegir una imagen pinta VEIL con sus colores sin tocar el escritorio ni la configuración. Esc, Atrás o cerrar el panel devuelven el aspecto anterior.
   - En una pantalla o en todas, con los seis ajustes de Windows. Desenfocar y oscurecer usan una copia en `cache/`; el original no se modifica.
   - **Volver al que tenía** está siempre a la vista. Antes del primer cambio se guarda la imagen de cada pantalla, el ajuste y la presentación en `copias/fondo-original.toml`. Si la persona cambia el fondo desde Windows y después desde VEIL, se guarda el nuevo.
   - **Videos.** MP4, M4V, MOV, MKV y WebM, uno solo o carpetas enteras hasta tres niveles. Elegir uno lo deja puesto, sin prueba, igual que una imagen. Se repite o pasa al siguiente cada tantos minutos o al terminar, en orden o al azar, con fundido. Mudo de fábrica. El que no se puede leer se salta y se dice cuál y por qué. Necesita a VEIL abierto; al volver sigue por donde iba.
   - Windows mantiene la presentación de fotos aunque VEIL esté cerrado. Si la carpeta solo tiene videos, se ofrece la pestaña Videos. El cambio según la hora, hasta cuatro momentos, lo hace VEIL. Aplicar una imagen a mano apaga el horario y el video.
   - Miniaturas de las imágenes visibles, con dos hilos como máximo. Una imagen que Windows no puede abrir lo dice en su tarjeta.
   - Si otro programa dibuja el escritorio, como LiveWall, se avisa y no se enciende ninguna escena. Verla en una ventana sigue siendo posible.
   - La copia aislada nunca cambia el fondo.
16. **Escenas.** Páginas HTML detrás de los iconos, en `veil-scene.exe`. Veinte de fábrica y las propias. Doce se dibujan con WebGL2. Ninguna usa la red ni bibliotecas de terceros; cada una limita su resolución interna y, sin movimiento, queda en un cuadro quieto. [Cómo hacer una](../ESCENAS.md).
   - Las de fábrica quedan encendidas al elegirlas. Una ajena se prueba 15 s detrás de los iconos la primera vez y queda solo si la persona contesta que sí; si nadie contesta, la página lo dice y ofrece encenderla. **Escritorio limpio** es la alternativa: tapa los iconos.
   - Antes de encenderla se ve qué recibe. Nunca recibe el teclado ni sale a la red. El ritmo del sonido se enciende aparte.
   - **Agregar un HTML** acepta un archivo `.html` o `.htm`, o una carpeta. De la carpeta se abre lo que diga `LivelyInfo.json`, la `index.html` de más afuera o la única página que haya. VEIL copia todo a `escenas/`, escribe la ficha y saca la `vista.jpg` abriendo la página tres segundos fuera de la pantalla. El nombre sale de la ficha de Lively, del `<title>` o del archivo. Lo que una página no usa no se copia; los enlaces a otros lugares, más de 200 MB o más de 2000 archivos se rechazan con el motivo. Una carpeta con `escena.toml` entra como escena ya armada.
   - **Interactivo**, en cada escena: quieto, sigue al ratón, o con clics y rueda. Una página agregada empieza siguiendo al ratón; las de VEIL ofrecen solo lo que usan. Los clics y la rueda llegan solo desde el escritorio vacío, nunca desde un icono, un widget, una ventana, el dock o la barra. VEIL no le saca nada a Windows: el clic derecho llega a la página y también abre el menú del escritorio. Cambiarlo no vuelve a abrir la escena.
   - **Mirar también sobre las ventanas**: la página sigue recibiendo la posición del puntero cuando está sobre otra ventana, hasta 30 veces por segundo y solo si se movió. Nunca qué hay debajo ni los clics. Detenida, tapada o en «quieto», VEIL no mira el ratón.
   - Si la página pide un archivo de internet, o uno que no está en su carpeta, se avisa una vez y su ficha dice cuál: el sitio y el nombre del archivo, sin el resto de la dirección.
   - Se detiene en cada pantalla tapada en más del 95 % de su área útil y se cierra al minuto. Se cierra enseguida con algo a pantalla completa, ahorro de energía, sesión bloqueada, pantalla apagada o conexión remota. Con batería se detiene, baja a 15 cuadros o sigue, según `battery`.
   - Con el movimiento reducido se muestra `vista.jpg` quieta.
   - Por encima del 15 % de la placa de video durante 30 s baja los cuadros y avisa una vez; no se aplica a los videos. A la tercera falla en un minuto queda apagada.
   - Borrar una escena propia la manda a la Papelera. Importar una con el mismo identificador hace lo mismo con la anterior.
   - Sin WebView2 las escenas no se encienden, se explica y se ofrece la página de Microsoft. VEIL no lo descarga. Los videos no lo necesitan.
17. **Widgets.** Recuadros sobre el escritorio, siempre debajo de las ventanas y sin aparecer en `Alt + Tab`. Hasta 40, en una grilla de celdas de 88 unidades por pantalla. En el medio de la pantalla hay siempre una división: algo de dos o cuatro celdas queda centrado como la isla, y al arrastrarlo una línea lo marca. De fábrica no hay ninguno.
   - Veintitrés: Reloj, Calendario, Música, Sistema, Batería, Notas, Tareas, Accesos, Fotos, Cuenta atrás, Escena, Clima, Agenda, Relojes del mundo, Luna, Hábito, Pomodoro, Frase del día, Mascota, Botones, Volumen, Papelera y Adorno. En chico, mediano o grande; la escena usa celdas libres, de 2 × 1 a 16 × 10.
   - Tienen forma de objeto: reloj de pared, tocadiscos, casete, papel adhesivo, libreta, temporizador de cocina. Los once anteriores conservan el diseño plano en quien ya los tenía, y «Plano» se puede elegir siempre. Con contraste alto son planos y usan los colores del sistema.
   - Vaciar la Papelera desde su widget pide confirmación en dos pasos. La mascota y los adornos no se mueven sin `motion`.
   - Con `Win + D` siguen a la vista y al volver las ventanas quedan otra vez debajo.
   - No toman el teclado hasta que se pulsa para escribir. Esc termina. Lo escrito se guarda a los 500 ms, y siempre al salir de la nota, bloquear o cerrar.
   - Si falta la pantalla de un widget, o su celda está ocupada, se muestra en el hueco más cercano sin cambiar lo guardado: al volver la pantalla vuelve solo. Si a la pantalla le falta una sola columna, los que estaban contra el borde derecho siguen ahí y corren un lugar a sus vecinos.
   - Se agregan con un clic desde Personalización → Widgets o el menú del logo, en el primer hueco.
   - **Mover y ordenar**: arrastrar desde la bandeja, mover, cambiar el tamaño desde la esquina y quitar. Con teclado: Tab para elegir, flechas para mover, Ctrl y flechas para el tamaño, Supr para quitar, Enter para guardar y Esc para cancelar. Pasar a otra ventana guarda.
   - Un widget que falla muestra «Tuvo un problema» con Reintentar y Quitar. Los demás siguen.
   - Los tapados no se dibujan. Con ahorro de energía, Sistema pasa de medir cada 2 s a cada 60.
   - «Solo texto» elige letra clara u oscura según el fondo que tiene debajo, con sombra.
   - Hasta dos escenas a la vez en recuadros, sin clics.
18. **Vista de reposo.** Hora, fecha, música, una nota y batería sobre el fondo, un color, una carpeta o una escena. Se abre desde el logo, el buscador o un atajo, o sola después de `idle` minutos. De fábrica no entra sola.
   - No entra sola con algo a pantalla completa, un video o una llamada que mantienen la pantalla encendida, ni otro protector.
   - Se cierra con una tecla, un clic o un movimiento de más de 12 píxeles. Los botones de la música no la cierran.
   - **No protege la sesión.** Para eso está `lock`: al volver, si pasaron los segundos de gracia, o apenas pasan. Bloquea Windows, con su propia pantalla; VEIL no dibuja ningún campo de contraseña.
   - El texto se corre 8 píxeles por minuto, en ronda.
   - **Protector de pantalla.** «Preparar…» copia VEIL como `VEIL reposo.scr` y abre el panel de Windows, donde lo elige la persona. En ese caso el bloqueo lo decide Windows.
   - La copia aislada la dibuja fuera de la pantalla y nunca bloquea.
19. **Indicador.** Una píldora con el volumen, el brillo, el bloqueo de mayúsculas o la canción. Varias pulsaciones actualizan la misma y sale a los 1,2 s. Deja pasar los clics, no toma el foco y no aparece en pantalla completa.
   - De fábrica solo con lo que se cambia desde VEIL. Windows sigue mostrando el suyo y no hay forma admitida de apagarlo: con «Mostrar siempre» se ven los dos, y se avisa.
20. **Avisos.** Los de Windows, agrupados por aplicación. Apagado de fábrica. El acceso se pide al abrir la página, no al iniciar, y se consulta antes de cada lectura.
   - Se leen cada 5 s, cada 1 s con la página abierta y nunca con la sesión bloqueada. No se guarda nada en disco.
   - El número sobre un icono del dock es la cantidad de avisos, no la insignia que dibuja la aplicación.
   - VEIL no muestra globos propios. Pulsar un aviso abre la aplicación: Windows no permite activar el aviso en sí.
   - Un programa sin instalar puede perder este acceso. Si Windows deja de responder, la página lo dice y ofrece abrir los suyos.
21. **Espacios de trabajo.** Hasta nueve. «Guardar como espacio» toma las ventanas a la vista, su pantalla y su lugar relativo, sin títulos ni documentos.
   - Al abrirlo se reutilizan las que ya están, se inician las que faltan y cada una se ubica al aparecer, hasta 10 s. Se puede cancelar y deshacer: cada ventana vuelve a donde estaba.
   - Las ventanas de administrador no se pueden mover y se dice. A las de tamaño fijo se las respeta.
   - **Disposiciones.** Mitades, tercios, cuartos y principal con pila para la última ventana usada. `Ctrl + Alt` con flechas viene apagado: VS Code y los editores de JetBrains usan esas teclas.
22. **Reglas.** «Cuando pase esto, hacé aquello», hasta 20, sin comandos ni guiones. Vienen cuatro de ejemplo, apagadas.
   - Al dejar de cumplirse vuelve lo anterior, salvo lo que se haya cambiado a mano mientras tanto. El archivo guarda siempre la configuración de la persona, nunca lo que puso una regla.
   - Controles muestra cuál está en curso y permite pausarla. Como máximo un cambio por regla cada 5 s.
23. **Carpetas, Papelera y accesos en el dock.** Se agregan con clic derecho en el fondo del dock o desde Personalización → Dock, y se acomodan arrastrándolos.
   - Una carpeta abre su contenido en una grilla, lo más nuevo primero. Papelera dice cuántos elementos tiene; vaciarla pide confirmación siempre. Un separador ocupa menos y no se amplía. Una acción es cualquiera del catálogo.
24. **Herramientas cortas.**
   - **Temporizador y pomodoro** (25 y 5 minutos) en la píldora del reloj del dock, que aparece aunque el reloj esté apagado. Cada tanda espera a que se la empiece.
   - **Mantener despierto** 30 minutos, una hora o hasta apagarlo. Una taza bajo la hora lo recuerda. Cerrar la tapa o suspender a mano sigue funcionando.
   - **Cuentagotas.** Una lupa sigue al puntero; un clic copia `#rrggbb` y las flechas afinan de a un píxel. Se lee solo el píxel elegido.
   - **Nota rápida.** Las mismas notas de los widgets, en un panel. Se guardan solas.
   - **Esquinas activas.** Una acción por esquina, después de 200 ms. No actúan al arrastrar, en pantalla completa ni en una esquina que da a otra pantalla. De fábrica no hacen nada.
25. **Juegos y presentaciones.** Después de un segundo con algo a pantalla completa en la pantalla del dock, un juego en exclusiva, el modo de presentación de Windows o una aplicación elegida al frente, VEIL oculta el dock y las barras, cierra escenas y suelta sus relojes e hilos: cero repintados. Al terminar, vuelve todo.
   - Quedan solo el fin de «mantener despierto» y la alarma del temporizador, que se cuenta al volver. Un atajo de VEIL lo interrumpe.
26. **Lo que Windows no garantiza.** Ocultar la barra, leer la bandeja, leer los anclados y poner escenas detrás de los iconos usan partes de Windows sin contrato público. Al iniciar y cada vez que Explorer se reinicia, VEIL comprueba en otro hilo que sigan como las conoce.
   - Si una cambió, usa su reserva, marca el logo y lo explica una vez en Avanzado: la barra queda a la vista, la bandeja se abre desde Windows, quedan los últimos anclados leídos o el escritorio vuelve al fondo fijo.
   - Con un Windows nuevo la barra no se oculta hasta terminar la comprobación. Avanzado muestra el estado de cada función, con su interruptor.
   - Lo que la persona quiere y lo que se pudo van por separado: un fallo no cambia `replace_taskbar`. El auxiliar espera a que la barra exista, reintenta a los 2, 10 y 60 segundos y cada vez que Explorer se reinicia. Si no hay caso, avisa una vez, marca el logo y Avanzado dice el motivo con «Volver a probar».
   - Con la barra oculta, el dock llega al borde aunque Windows no haya devuelto su franja. Lo que apartó otro programa se respeta.
   - Si se cierra VEIL o su auxiliar por cualquier motivo, el otro devuelve la barra enseguida. Si se cierran los dos a la vez, vuelve al abrir VEIL o con `Restaurar barra.cmd`.
27. **Instalar, actualizar y quitar.** `VEIL-<versión>.exe`, sin permisos de administrador, o la carpeta portable.
   - Copia en `%LOCALAPPDATA%\Programs\VEIL`, crea el acceso del menú Inicio y la entrada de Aplicaciones instaladas. Si encuentra una copia en uso con sus ajustes, ofrece traerlos y no toca el original.
   - Actualizar pide a la copia abierta que salga, sin forzarla, y cambia los archivos por nombre: si algo falla, queda la versión anterior. Una versión más vieja pide confirmación.
   - Quitar devuelve la barra de Windows antes que nada y conserva los ajustes, salvo que se marque lo contrario. Solo borra lo que VEIL copió.
   - **Abrir VEIL con Windows** es una tarea al entrar, del propio usuario, sin administrador ni demora, y solo si la persona lo acepta. Se pregunta una vez, el segundo día. Si Windows no deja crearla queda el acceso de la carpeta de Inicio. Al actualizar, ese acceso se cambia por la tarea, salvo que esté apagado en el Administrador de tareas.
   - **Actualizarse solo** (`updates`, encendido de fábrica). A los dos minutos de abrir y después una vez por día, VEIL lee `SHA256.txt` de la última versión publicada en GitHub. Si es más nueva, baja `VEIL-<versión>.exe` a `cache` y comprueba su suma al recibirlo y otra vez al abrirlo. Una publicada como previa no cuenta.
   - Se instala con la pantalla apagada, la sesión bloqueada o cinco minutos sin tocar nada, sin video ni pantalla completa. Espera a que terminen un temporizador, **Mantener despierto**, la voz, una respuesta del asistente o algo a medio editar, y que la batería pase del 20 %. Una conversación, lo copiado o una ventana de VEIL abierta la demoran hasta un día.
   - `--actualizar <carpeta>` reemplaza sin preguntar la copia abierta ahí. Mira a la nueva durante treinta segundos: si se cierra con un error, vuelven los archivos anteriores, VEIL se abre con el motivo y esa versión no se instala más sola.
   - Con una conexión de uso medido no baja nada por su cuenta. Un tropiezo al buscar sola no se cuenta; si la pidió la persona, sí. Una copia compilada a mano no se actualiza; una portátil, sí.
   - No hay firma. `SHA256.txt` permite comprobar el archivo.
28. **Bienvenida.** La primera vez, cuatro pasos que se pueden saltear: estilo, aplicaciones, barra de Windows y atajos. Nada cambia en Windows hasta aceptarlo. Ocultar la barra va primero y como recomendado, sin elegirse solo; a quien saltea ese paso, o actualiza con la barra a la vista, una tarjeta se lo pregunta una vez. Se vuelve a ver desde Avanzado. Tras actualizar, una tarjeta cuenta las novedades, una sola vez.
29. **Teclado y lector de pantalla.** `Ctrl + Alt + F6` entra en la barra; otra vez, o Tab, pasa al dock. Flechas, Enter, tecla Menú y Esc, que devuelve el foco a la ventana anterior.
   - La barra, el dock, los paneles, los menús, el buscador y los widgets publican nombre, tipo, estado y acción de cada control por UI Automation. Sin un lector abierto no se publica nada.
   - Con contraste alto se usan los colores del sistema y el estado apagado se distingue por el contorno.
   - **Límites.** Los widgets se operan desde el lector, pero no toman el foco del teclado. El lienzo de «Mover y ordenar» y la vista de reposo no se exponen.
30. **Privacidad.** Una página con cada cosa que VEIL lee, dónde queda y su interruptor. **Apagar todo** las detiene a la vez. No hay cuenta ni medición de uso. De fábrica VEIL se conecta solo para preguntar si salió otra versión, sin mandar nada de la persona, y se puede apagar. También lo hacen el clima, los calendarios suscritos, el asistente y las automatizaciones, cada uno con su interruptor y diciendo qué manda y a dónde, y las descargas del reconocedor de voz y de las voces naturales, solo a pedido.
   - **Borrar datos** pide confirmación y avisa que incluye las notas. Borra uso, registros, copias, caché, notas y tareas. Conserva ajustes, temas, perfiles, iconos, escenas, el protector de pantalla y lo que no es de VEIL. Si el fondo puesto salió de VEIL, conserva esa imagen y la anterior.
   - **Diagnóstico.** Versión, compilación de Windows, pantallas, estado de lo que depende de Windows por dentro y atajos ocupados. Se lee antes de copiarlo y no incluye títulos, rutas ni aplicaciones.
31. **Acerca de.** Versión, compilación de Windows, qué cambió, ayuda sin conexión y licencias de las bibliotecas incluidas. También dice quién lo hace, con un enlace a su perfil y otro para darle una estrella al proyecto; los dos están además en el menú del logo. Se abren en el navegador y solo con un clic.
32. **Idiomas.** Inglés de fábrica y español con `language = "es"`. Se elige en el primer paso de la bienvenida o en Personalización → Inicio, y cambia todo VEIL sin reiniciar.
   - Alcanza a menús, paneles, widgets, ayudas, lector de pantalla, ayuda sin conexión, plantilla de escenas, escenas de fábrica e instalador. Fechas, decimales, porcentajes y unidades siguen al idioma elegido y no al de Windows.
   - No se traduce lo que viene de afuera: nombres de aplicaciones, husos horarios, distribuciones de teclado, ni temas, perfiles y reglas propios.
   - Una configuración sin `language` abre en inglés. Los identificadores de `config.toml`, las carpetas y las funciones de `veil.js` no cambian con el idioma.
33. **Instalador.** Ventana propia en los dos idiomas, con el cambio de idioma a la vista. Muestra qué va a hacer antes de hacerlo, ofrece traer los ajustes de otra copia y, al terminar, abrir VEIL o darle una estrella.
   - Se maneja con teclado y con lector de pantalla: los botones y los textos son controles de Windows. Sin animaciones si Windows las tiene apagadas, y con los avisos comunes de Windows si hay contraste alto.
   - Si se lo lee en español y es la primera vez, VEIL arranca en español.
34. **Calendario.** La hora de la barra abre el mes con el día elegido y sus eventos; «Agrandar» abre la página completa, de 1000 × 680, con Mes, Semana y Agenda.
   - Un evento tiene título, principio, fin o días enteros, lugar, enlace, notas, calendario, color, varios recordatorios y una repetición diaria, semanal, mensual o anual, cada tantas veces, sin fin, hasta un día o una cantidad. Un repetido se cambia o se borra solo, desde ese en adelante o entero. Todo cambio se puede deshacer.
   - Se escribe con una frase, en español o en inglés, y se ve lo que VEIL entendió antes de guardarlo.
   - Los eventos quedan en el equipo, en `agenda\*.ics`. Un calendario suscrito es de solo lectura, se baja cada 15 minutos solo si la persona lo agregó, y su dirección vive en el Administrador de credenciales.
   - Los recordatorios salen una vez; los que se perdieron con el equipo dormido salen al volver, juntos. «Borrar datos…» no toca los eventos: tienen su propia pregunta.
35. **Isla.** Una pieza arriba, en el centro, que cambia de forma: en reposo, asomada con lo que está en marcha, con un aviso, y abierta con seis solapas: Ahora, Avisos, Agenda, Asistente, Conexiones y Estante. Se abre con un clic, con `Ctrl+Alt+I`, con la rueda o arrastrando hacia abajo; `Esc` la cierra y devuelve el foco. Encendida de fábrica; se apaga y se ajusta en Personalización → Isla.
   - Estilo `notch`, pegada al borde, o `pill`, separada. Color `black`, `bar`, con el tono y la transparencia de la barra, o `glass`, con el tono del tema. `black` y `glass` llevan opacidad propia, de 55 a 100 %, que sube sola si hace falta para leer; abierta lleva más, por la letra chica. Sin transparencia en Windows es opaca. El `style = "glass"` de la 1.2.0 se lee como `pill` con `bar`. En tres tamaños, en la pantalla principal o en la del puntero.
   - En reposo muestra, en el orden elegido, la canción, el temporizador, el próximo evento, el asistente, una automatización en marcha, «Mantener despierto» y si un programa usa el micrófono o la cámara. Eso último se lee de lo que Windows anota para su página de privacidad: no abre ningún dispositivo.
   - El volumen y el brillo salen en la isla y no en el indicador mientras esté encendida. Un aviso se queda los segundos de `stay`, o hasta que se retira el puntero.
   - **No molestar** por un rato, hasta apagarlo o con horario: lo que llega va a la bandeja sin asomarse. Los recordatorios de la agenda siguen el mismo ajuste.
   - **Estante**: hasta 40 archivos que se dejan a mano arrastrándolos. Guarda dónde están, no una copia, y se vacía al cerrar VEIL.
   - Se esconde con un juego o una presentación a pantalla completa. Con `motion` apagado cambia sin resorte. Con contraste alto usa los colores del sistema. Se recorre con teclado y con lector de pantalla.
36. **Clima.** Apagado de fábrica. El lugar se elige escribiendo una ciudad: VEIL no averigua dónde está la persona. Está en la barra, en un widget, en la isla y en su página, con 24 horas y siete días. El aviso de lluvia es aparte.
   - Datos de Open-Meteo, sin cuenta ni clave. Se piden cada media hora, solo si algo los muestra, con las coordenadas redondeadas a dos decimales.
   - Sin conexión se muestra lo último que se supo, con su hora.
37. **Asistente.** Apagado de fábrica. ChatGPT con el plan de la persona; OpenRouter, que tiene modelos gratis; NVIDIA, Claude u OpenAI con una clave; una dirección compatible u Ollama en el mismo equipo. Se usa desde su panel, la isla o el buscador.
   - **Su panel.** Lo abre y lo cierra el módulo `asistente` de la barra, que viene al lado de Inicio y se suma una sola vez a las barras que ya existían. Se abre a la izquierda, entre la barra y el dock, con todo el alto; `mind.side` lo pasa a la derecha o al medio. Fijado (`mind.pin`) sigue abierto al pasar a otra ventana, sin quedarse con el teclado ni contar como la ventana activa. Otra página de VEIL ocupa su lugar y al cerrarla vuelve; con una ventana a pantalla completa se corre y vuelve después. En el medio no se puede fijar. El clic derecho en el módulo lleva a sus ajustes: no abre el micrófono.
   - **Cambiar el aspecto.** Tema, modo, fondo animado y una lista cerrada de 32 cosas: acento, material, iconos, medidas del dock, barra, isla, tamaños, desenfoque, animaciones, widgets y dónde se abre el panel. Todo lo que se pide junto se aplica y se deshace junto. Quedan afuera lo que cambia a Windows, el inicio automático, los atajos y los permisos.
   - **ChatGPT con su plan.** «Continuar con ChatGPT» abre la página de OpenAI en el navegador; la contraseña no pasa por VEIL. Conectar enciende el asistente y elige el primer modelo que ofrece el plan. Mientras se usa, la página del asistente dice «Usando tu plan de ChatGPT» y tiene «Ver uso». Si el plan se agotó o la sesión terminó, lo dice y ofrece qué hacer. Desconectar, borrar los datos y desinstalar quitan la sesión de este equipo y le avisan a OpenAI.
   - **OpenRouter** se conecta desde su página en el navegador, sin copiar una clave, y queda elegido el que reparte entre los gratis. VEIL dice cuántos pedidos gratis entran por minuto y por día y cuándo se terminaron. Si un modelo gratis guarda lo que se le manda, lo dice.
   - **NVIDIA** usa una clave de prueba. Sus condiciones prohíben datos personales: por eso con ella no se pueden encender los permisos de leer notas, calendario y equipo, y la página lo dice antes de pegar la clave.
   - **Elegir el modelo.** La lista la da cada servicio y se busca escribiendo. Marca los gratis, los que entienden imágenes, los que pueden hacer cosas y cuánto texto les entra. Un nombre que no figura también se puede usar. Se cambia desde Conexiones o arriba de la conversación.
   - **La conversación.** Las respuestas muestran títulos, listas, casillas, tablas, fórmulas sencillas y código con colores. Cada cuadro de código se copia aparte. Una pregunta se puede cambiar: lo que seguía se va. Una respuesta se puede volver a pedir, también con otro modelo. Cada paso que dio se abre para ver qué leyó.
   - **Imágenes.** Hasta cuatro por pregunta: pegadas, arrastradas o elegidas. Se achican a 1568 puntos y se les quita el lugar y la fecha de la foto antes de mandarlas. Con un modelo que no ve, se dice antes.
   - **Páginas.** Si se le pide algo para ver o usar, escribe una página entera. **Ver** la abre en su ventana, con teclado y sin internet; **Usar como fondo** la suma a las escenas de la persona y la pone. Un pedazo de HTML suelto solo se copia.
   - **Guardar conversaciones.** Apagado de fábrica. Quedan hasta cien, cifradas para la cuenta de Windows de la persona; se buscan, se siguen y se borran de a una. Apagarlo las borra todas.
   - **Ancho y letra.** De 400 a 760 puntos y de 13 a 20.
   - **Quién atiende.** Vel, un robot, o Tul, un gato. Vive en la barra, en la isla mientras contesta y en su panel, donde saluda, escucha, piensa, escribe, habla, festeja y se duerme de noche. Mira al puntero solo dentro del panel. Un clic le hace un mimo. Con las animaciones apagadas, o con No molestar, es un dibujo quieto. También puede ser el logo o un icono. Su dibujo sale del código y toma el acento del tema.
   - La clave vive en el Administrador de credenciales de Windows. No pasa por `config.toml`, los perfiles, el registro ni el diagnóstico.
   - Nada sale hasta que alguien pregunta. La conversación queda en memoria y se va al cerrar VEIL, salvo que se elija guardarla. Un archivo se adjunta solo si se lo arrastra o se lo elige.
   - Hace una lista cerrada de cosas: temporizador, No molestar, el aspecto, abrir una aplicación, buscar, correr una automatización propia, sumar y tachar tareas, escribir notas, poner un widget, y agregar, cambiar o cancelar eventos. Todo cambio en el calendario y toda automatización se muestran antes y esperan un sí. No manda mensajes y no corre comandos. Con un documento adjunto no puede hacer ninguna, para que un texto ajeno no dé órdenes.
   - **Leer lo de la persona.** Las notas con las tareas, y el calendario, son dos permisos apagados de fábrica. Los pide la primera vez que hacen falta, diciendo a qué servicio va lo que lea, y se retiran al cambiar de servicio. Lo leído viaja marcado como texto ajeno y, desde ese momento, buscar en internet también espera un sí.
   - **Buscar en internet.** Permiso aparte, apagado de fábrica. Busca el servicio elegido, en un pedido que lleva solo la pregunta: ni la conversación ni lo leído. Con una dirección compatible o con Ollama se le pregunta a Wikipedia. La respuesta marca de dónde salió cada dato y abajo están las fuentes, con su título y su sitio; se abren con un clic. Después de leer algo de la persona o del equipo, cada búsqueda muestra el texto exacto y espera un sí.
   - **Mirar el equipo.** Otro permiso apagado de fábrica. Lee la versión de Windows, el procesador, la memoria, los discos, las pantallas, la batería, si hay red y qué programas gastan más. No cambia nada, no cierra programas y no lee archivos, direcciones, el nombre de la red ni de los discos, ni de quién es el equipo.
   - Los dos se retiran al pasar a otro servicio de internet. Mientras busca o mira, VEIL sigue contestando y Parar lo corta.
   - **Deshacer.** Cada nota, tarea, widget, evento o cambio de aspecto tiene «Deshacer» al lado, mientras no haya cambiado de nuevo. También se le puede pedir: deshace lo último que hizo.
   - **Hablarle.** Con el micrófono de la página o de la isla, o `Ctrl+Alt+H`. Se ve lo que va entendiendo; al terminar la frase se manda, `Enter` la manda antes y `Esc` la descarta. Se entiende en el equipo, en inglés, español, italiano o portugués; ningún audio sale ni se escribe. El micrófono se abre solo a pedido y se corta al cerrar donde se ve o al bloquear la sesión. No hay palabra que lo despierte.
   - **El reconocedor** no viene con VEIL: son 34 MB que se descargan solo si la persona lo acepta, con la suma comprobada, y se borran desde Conexiones.
   - **Contestar en voz.** Apagado de fábrica. Solo lee lo que se preguntó hablando, con la voz elegida. Un pedido de permiso se lee y acepta «sí» o «no» dichos; cualquier otra cosa no acepta nada. Con otro interruptor vuelve a escuchar después de contestar; el silencio termina la charla. El parlante de cada respuesta la lee a pedido.
   - **Quién contesta.** Una lista en Conexiones con las voces de Windows de ese idioma y, si se bajaron, diez naturales. Cada una tiene su botón para escucharla sin elegirla. Sin elegir, habla la primera de Windows.
   - **Las voces naturales** no vienen con VEIL: son 498 MB que se descargan solo si la persona lo pide, viendo antes cuánto pesan, cuánta memoria usan, qué idiomas hablan y su licencia, que prohíbe algunos usos. La descarga se cancela, sigue desde donde quedó y comprueba cada archivo. Funcionan sin internet. Al terminar se mide si el equipo las prepara a tiempo; si es lento, se dice y se aconseja una de Windows. Si fallan, contesta la de Windows y se dice por qué, una vez. Se borran desde el mismo lugar.
38. **Conexiones.** Todas apagadas de fábrica, en Personalización → Conexiones.
   - **Buzón.** Otros programas del equipo le avisan a VEIL en `127.0.0.1:47600`, con una ficha secreta. Rechaza lo que venga de una página web y acepta hasta 64 KB por aviso y 60 avisos por minuto. Lo que llega solo se muestra: no se ejecuta nada y un enlace se abre con un clic y solo si es `https`.
   - **Recetas** para copiar: Claude Code, Codex, n8n, PowerShell y curl. VEIL no toca la configuración de esos programas.
   - **Automatizaciones propias.** Hasta 24 direcciones de webhook, de n8n o de otro servicio, que se corren desde la isla, el buscador, un atajo, un menú, el dock o una regla.
   - **n8n.** Con su dirección y su clave se ve cómo le fue a cada flujo. **ntfy** trae los avisos de un tema, que lee cualquiera que sepa su nombre.
   - Fuera del equipo o de la red de la casa solo se habla por `https`, y no se siguen redirecciones con la clave encima.

## Configuración

La versión 0.2 cambia el formato de 0.1. Usar la plantilla del repositorio; `scheme` se reemplaza por `style`. Los tamaños del dock, la barra y los paneles se multiplican por el DPI del monitor. El tamaño solicitado se reduce para que quepan las aplicaciones, con desplazamiento si todavía no caben.

| Clave | Valores |
|---|---|
| `language` | `en` o `es`. Por defecto `en`. |
| version | 2. Los archivos sin versión se migran con una copia en copias/. Los números fuera del rango se acotan con aviso. |
| `size`, `gap`, `margin`, `radius` | 18–72, 0–32, 0–180, 0–80. `margin` es la distancia real al borde del dock. |
| updates | Buscar, bajar e instalar sola la versión nueva. Activado por defecto. |
| recent_files | Mostrar hasta ocho documentos recientes en el menú de cada aplicación si Windows lo permite. Activado por defecto. |
| clock12, show_date | Reloj en formato de 12 horas (apagado) y fecha si cabe (activada). Se cambian con clic derecho en el reloj. |
| bar_language, bar_battery | auto oculta el idioma con una sola distribución y la batería cuando solo hay CA. always los conserva si hay espacio. |
| media_title | Tope del título en la barra de 60 a 360 unidades. Por defecto 180. |
| media_accent | Usar el color de la portada con contraste mínimo de 3:1. Por defecto activado. |
| bar_media, media_rest, media_ignore | Música en la barra. auto conserva una pausa escuchada durante 0–60 minutos (5 por defecto), always conserva los controles y never los oculta. Lista de identificadores de aplicación que se omiten. |
| `bar_shape` | `curve`, `float` o `flat`. Por defecto `curve`. |
| `bar_height`, `bar_icons`, `bar_curve` | 18–48, 10–28, 0–32. Por defecto 22, 13 y 14. El icono nunca supera el alto de la barra. |
| `zoom`, `spread` | 1,0–2,3 veces; radio de 1–5 posiciones. Escribir decimales con punto. |
| `opacity`, `style` | 0.55–1.0; `glass`, `material`, `minimal`. `opacity` se usa en el dock cuando no hay desenfoque. |
| `blur`, `tint` | Desenfoque del fondo y cantidad de color, 0.5–0.95. Por defecto `true` y `0.62`. Opcionales en configuraciones anteriores. |
| `theme`, `theme_shape` | Identificador del tema; vacío usa los colores calculados. `theme_shape` permite que también cambie radios, borde, sombra y tinte. Por defecto vacío y `true`. |
| `accent_from` | `theme` respeta el acento del tema, `wallpaper` lo toma del fondo y `manual` usa `seed`. |
| `mode`, `light_from`, `dark_from` | `dark`, `light`, `windows` o `schedule`, con dos horas `HH:MM`. Reemplaza a `dark`, que se migra. Por defecto `dark`, 07:00 y 19:00. |
| `wallpaper`, `seed` | Usar el color del fondo y color `#RRGGBB` de reserva o manual. |
| `font` | Familia instalada. Si falta se usa Segoe UI. |
| `border`, `border_alpha`, `border_color`, `border_glow` | Grosor 0–4 de a medio, intensidad 0–1, color `edge`, `accent` o `#RRGGBB` y brillo interior arriba. Por defecto 1, 0.2, `edge` y `false`. |
| `shadow` | 0–1. Por defecto 0.35. Con 0 no se crea ninguna ventana. |
| `panel_radius`, `inner_radius` | Redondeo de paneles 0–32 y de botones y realces 0–20. Por defecto 20 y 12. |
| `text_scale`, `panel_scale`, `view_scale` | 0.85–1.5, 0.85–1.4 y 0.7–1.3. |
| `density` | `compact`, `normal` o `wide`: filas de 32, 36 y 44 en los paneles. |
| `link_sizes` | Mantener la proporción al cambiar el tamaño del dock. Por defecto `true`. |
| `dot_size`, `dock_pad` | Indicadores 2–8 y relleno 3–24, donde 3 es automático. Por defecto 4 y 3. |
| `dock_edge`, `dock_reserve` | `bottom`, `left`, `right` o `top`, y reservar lugar. Por defecto `bottom` y `false`. |
| `material`, `shine`, `saturation` | `plain`, `glass`, `liquid` o `frost`; brillo 0–1 y viveza de lo que se ve detrás 1–2. De fábrica `glass`, 0.6 y 1.4. |
| `ornament` | `theme`, `none`, `petals`, `bows`, `hearts`, `stars` o `sparkles`. De fábrica `theme`. |
| `icon_style`, `icon_shape` | `original`, `gradient`, `glass`, `pastel`, `clay`, `neon`, `outline`, `plate` o `mono`; y `rounded`, `circle`, `squircle`, `flower`, `heart` o `hexagon`. De fábrica `original` y `squircle`. |
| `icon_color`, `icon_scale`, `icon_signs` | `icon`, `accent`, `theme` o `#rrggbb`; lo que ocupa el signo en su placa; y usar los dibujos de VEIL en las aplicaciones comunes. |
| `theme_icons` | Que un tema cambie también los iconos y el adorno. Por defecto `true`. |
| `bar_gap` | Aire entre módulos de la barra, 0–16. Por defecto 8. |
| `profile` | Último perfil elegido. Informativo. |
| `[icons]`, `[names]` | Identificador de aplicación a archivo de `iconos/` y a nombre propio. |
| `sync_taskbar`, `motion`, `clock`, `auto_hide`, `bar` | Booleanos. `auto_hide` está activo de fábrica para el dock. `zoom = 1.0` desactiva la ampliación. |
| `monitor` | Índice desde cero; si falta el monitor se usa el principal |
| `replace_taskbar` | `false` por defecto. `true` oculta la barra de Windows durante la sesión con restauración mediante auxiliar. Solo lo cambia la persona. |
| `tray` | Leer los iconos de la bandeja de Explorer. Por defecto `true`. En `false` el botón abre la de Windows. |
| `reserve_bar`, `all_displays` | Reserva superior de VEIL y barra superior por pantalla. Por defecto `true` y `false`. |
| `seconds`, `widgets` | Segundos en barra superior y acceso a Widgets en Sistema. Por defecto `false` y `true`. |
| `bar_left`, `bar_center`, `bar_right` | Módulos de cada zona, en orden: `inicio`, `asistente`, `buscar`, `sistema`, `titulo`, `musica`, `ventanas`, `reloj`, `hora2`, `idioma`, `red`, `sonido`, `bateria`, `recursos`, `bandeja`, `ajustes`, `separador`, `espacio`, `texto`. |
| `bar_text`, `second_zone` | Texto del módulo fijo y zona horaria de Windows de la segunda hora, con la ciudad elegida después de una barra: `SA Pacific Standard Time\|Lima`. Vacíos por defecto. |
| `[menus]` | `density` (`compact`, `normal`, `wide`: filas de 28, 34 y 42), `icons`, `shortcuts`, `delay` de 0 a 600 ms, `radius` de 0 a 24, o −1 para el del tema, `head`, `quick`, `tint` y `mark` (`soft`, `accent`, `line`). Una tabla por menú guarda lo oculto y el orden; `[[menus.custom]]`, las filas propias. |
| `[modules]` | Por módulo: aspecto (`icon`, `text`, `both`) y acción de cada clic y de la rueda. |
| `[displays]` | Módulos propios de una pantalla. Sin tabla usa los generales. |
| `alignment` | `left`, `center` o `right` para el dock. De costado, arriba, centro o abajo. |
| `group_windows`, `touch` | Agrupar ventanas por aplicación y tamaño mínimo de 48 unidades para iconos táctiles. Por defecto `true` y `false`. |
| [hotkeys] | Tabla de acción a combinación. vista.general usa Ctrl+Alt+O, veil.atajos usa Ctrl+Alt+/ y veil.entrar usa Ctrl+Alt+F6. Se migra overview_hotkey y la copia de prueba desactiva todos los atajos. |
| `[search]` | `history`, `files`, `clipboard` y `switcher` (booleanos; de fábrica `true`, `true`, `false` y `false`), `web` (`google`, `duckduckgo`, `bing` o `brave`), `skip_folders` (rutas absolutas) y `skip_apps` (nombres de programa). |
| `[launcher]` | `flower` (`launcher`, `overview` o `settings`), `style` (`card`, `full` o `list`), `position` (`center`, `dock` o `corner`), `columns` 4–10, `icon` 32–96, `width` 480–1200, `height` 400–900, `labels`, `recent` y `letters`. `[[launcher.groups]]` guarda las carpetas con `name` y `apps`. |
| `[wallpapers]` | `folders` y `files` (rutas que solo se leen), `blur` 0–100, `dim` 0–90, `colors`, `slides` (carpeta de la presentación), `minutes` 1–240, `shuffle` y `schedule`. `[[wallpapers.times]]` lleva `at` (`HH:MM`) y `file`, hasta cuatro. |
| `[scenes]` | `active` (identificador o vacío), `desktop` (permitirlas en el escritorio; de fábrica `true`), `battery` (`pause`, `slow` o `run`), `place` (`ask` hasta la primera prueba, `icons` o `bottom`), `spectrum`, `screens` (vacío es en todas), `beyond` (las que miran el puntero también sobre las ventanas) y `videos`, los agregados sin copiar. `[scenes.interactive]` guarda cuánto del ratón le llega a cada escena (`still`, `mouse` o `clicks`), solo si difiere de lo que pide su ficha. El `clicks = true` de la 1.3 se convierte en `"*" = "clicks"`, que vale para las escenas sin valor propio. `[scenes.options.<escena>]` guarda solo lo que difiere de su ficha. |
| `show_desk` | Mostrar los widgets. Por defecto `true`. |
| `[[desk]]` | Un widget por tabla: `id` propio, `kind` (`clock`, `calendar`, `music`, `system`, `battery`, `notes`, `tasks`, `links`, `photos`, `count`, `scene`, `weather`, `agenda`, `world`, `moon`, `habits`, `pomodoro`, `quote`, `pet`, `buttons`, `volume`, `bin` u `ornament`), `screen` (vacío es la del dock), `cell`, `size` (`small`, `medium`, `large`; la escena, `4x3`) y `options` con lo que difiere de fábrica. |
| `[rest]` | `idle` 0–60 minutos (0 es nunca), `lock` (`never`, `after` o `now`; de fábrica `after`), `grace` 0–60 s, `background` (`wallpaper`, `color`, `folder` o `scene`), `folder`, `scene`, `blur` y `dim` de 0 a 1, `blocks` (`hora`, `fecha`, `musica`, `notas`, `bateria`), `note`, `layout` (`center`, `left` o `corner`) y `screens` (`all`, `main` o `black`). |
| `[quick]` | `tiles`, mosaicos a la vista en orden, y `wide`, los que ocupan el doble: `wifi`, `bluetooth`, `oscuro`, `despierto`, `avisos`, `temporizador`, `mezclador`, `espacios`, `avion`, `nocturna`, `salida`, `transmitir`, `pantalla` y `energia`. |
| `[osd]` | `on`, `always`, `place` (`bottom`, `top` o `corner`), `style` (`bar`, `circle` o `number`) y `size` 0,8–1,6. De fábrica `true`, `false`, `bottom`, `bar` y 1. |
| `[notices]` | `on`, `hide` (texto oculto hasta pasar el puntero) y `count` (cantidad en el dock). De fábrica `false`, `false` y `true`. |
| `[agenda]` | `first` (`auto`, `monday`, `saturday` o `sunday`), `weeks` (número de semana), `alerts`, `remind` (minutos antes en un evento nuevo, −1 para ninguno) y `view` (`month`, `week` o `agenda`). De fábrica `auto`, `false`, `true`, `10` y `month`. |
| `[weather]` | `on`, `place`, `latitude`, `longitude`, `units` (`auto`, `c` o `f`) y `rain`. De fábrica apagado y sin lugar. |
| `[island]` | `on`, `style` (`notch` o `pill`), `color` (`black`, `bar` o `glass`), `tint` (0.55–1), `size` (`small`, `normal` o `large`), `hide`, `screen` (`main` o `pointer`), `open` (`click` o `hover`), `stay` en segundos, `sound`, `osd`, las listas `rest`, `tell`, `board` y `mute`, `silent`, y `hours` con `from` y `to`. De fábrica encendida, `notch`, `black`, opaca, `normal`. |
| `[mind]` | `on`, `provider` (`claude`, `chatgpt`, `openai`, `compatible` u `ollama`), el modelo de cada uno, `address`, `ollama_at`, `tools`, y los permisos `web` y `machine`. Nunca lleva claves ni la sesión de ChatGPT. De fábrica apagado. |
| `[hooks]` | `on` y `port` del buzón, `flows` y `flows_at` de n8n, `topics`, `topics_at` y `topic` de ntfy. Nunca lleva fichas ni claves. De fábrica todo apagado. |
| `[privacy]` | `windows` (ventanas abiertas) y `music` (lo que suena). De fábrica `true` los dos. Las demás fuentes conservan su clave: `scenes.spectrum`, `search.files`, `recent_files`, `search.clipboard`, `notices.on` y `search.history`. |
| `[tiling]` | `gap` 0–24 entre ventanas y `keys` para las flechas. De fábrica 8 y `false`. |
| `[corners]` | `top_left`, `top_right`, `bottom_left` y `bottom_right`: un identificador del catálogo, o vacío. |
| `[quiet]` | `on` y `apps`, las que lo activan aunque estén en ventana. De fábrica `true` y ninguna. |
| `[[spaces]]` | `name`, `profile` (opcional) y `[[spaces.windows]]` con `app`, `screen` y `area`, en fracciones del área útil. |
| `[[rules]]` | `name`, `on`, `when` (`hours`, `app`, `screen`, `battery`, `unplugged`, `network` o `idle`), `value`, `then` (`profile`, `theme`, `space`, `wallpaper`, `scene`, `dock`, `bar`, `notice` o `rest`) y `target`. |
| `live_previews` | Booleano. Por defecto `true`. En `false` no registrar miniaturas. |
| `pinned` | Lista de rutas absolutas de confianza a `.exe` o `.lnk`. También `carpeta:descargas`, `carpeta:C:\…`, `papelera:`, `separador:1` y `accion:<identificador>`. |
| `hidden`, `order` | Rutas generadas al quitar y reordenar anclados. Restaurar desde el menú contextual. |

## Archivos de la carpeta de datos

| Lugar | Contenido |
|---|---|
| `temas/`, `perfiles/` | Un TOML por tema o perfil propio, con `format = 1` |
| `uso.toml` | Cuántas veces y cuándo se abrió cada cosa. De lo escrito solo guarda las dos primeras letras. Se borra desde Personalización → Buscador o Privacidad |
| `cache/apps.toml` | Aplicaciones instaladas de la última lectura. Se puede borrar |
| `compatibilidad.toml` | Última comprobación de lo que depende de Windows por dentro, con su compilación |
| `bienvenida.toml` | Si terminó la bienvenida, si ya se preguntó por el inicio con Windows y la última versión abierta |
| `ventana.toml` | Lugar, tamaño y si estaba ampliada la ventana de Personalización |
| `actualizacion.toml` | Cuándo se buscó una versión nueva y cuál no anduvo en este equipo, con el motivo |
| `arranques.toml`, `veil.log` | Inicios recientes, para el modo seguro, y fallos sin contenido personal |
| `escenas/` | Una carpeta por escena propia o importada |
| `cache/fondos/` | Miniaturas y copias desenfocadas. Se puede borrar |
| `cache/webview/` | Datos del navegador de las escenas, separados de Edge |
| `notas/` | Un `.txt` por nota y por lista de tareas, y un `.habitos` por hábito. Quitar el widget no los borra |
| `agenda/` | Un `.ics` por calendario, que abre cualquier otro programa. «Borrar datos…» no los toca |
| `voz/` | El reconocedor de voz, si se descargó, y en `voz/natural/` las voces naturales con ONNX Runtime y lo que demora este equipo. Se borran desde Personalización → Conexiones y al desinstalar. Nunca hay audio |
| `cache/video.txt` | Con qué resultado se probó el video puesto de fondo. Se puede borrar |
| `VEIL reposo.scr` | Copia de VEIL como protector de pantalla, si se preparó |
| `copias/fondo-original.toml` | El fondo anterior al primer cambio |
| `iconos/` | PNG de 256 píxeles de los iconos elegidos. Se conservan al volver al de Windows, para poder deshacer |

El TOML se relee cada dos segundos, salvo durante el arrastre de un deslizador o mientras se prueba un tema. Los campos `bar_*` son opcionales en configuraciones anteriores. Los anclados locales adicionales se conservan al restaurar el orden de Windows. Una aplicación desanclada sigue visible mientras tenga ventanas abiertas.

## Pruebas manuales pendientes

Lo que falta comprobar con la persona o con otro equipo está en [Recorrido](ROADMAP.md), en cada versión. Lo principal: instalación, actualización y desinstalación reales, Narrador, dos monitores con escalas distintas, una suspensión de verdad y tres juegos a pantalla completa.
