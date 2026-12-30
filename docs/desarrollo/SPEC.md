# VEIL 1.1 · Contrato de uso

**Condición de uso:** ocultamiento de la barra nativa opcional y reversible. [Funciones y pruebas de aceptación](BARRA-WINDOWS.md).

## Componentes

1. **Dock.** Una instancia por sesión: abrir la misma versión muestra el dock 5 s, y abrir otra le pide salir a la anterior y ocupa su lugar. Centrado por defecto en el monitor elegido. Ocultar en pantalla completa si la ventana activa detectada coincide con los límites del monitor. Con `auto_hide`, se aparta cuando una ventana visible de cualquier aplicación ocupa el sitio del dock en reposo durante 220 ms, y vuelve 100 ms después de quedar libre. No cuentan las minimizadas, las de otro escritorio virtual, las capas que dejan pasar los clics ni un roce de 4 unidades. El puntero lo recupera al quedarse 100 ms en su borde, o 450 ms con un botón pulsado o si del otro lado sigue otra pantalla. Permanece mientras se usa: puntero encima, miniaturas, reordenado, su panel o Personalización.
   - `dock_edge` lo lleva abajo, a la izquierda, a la derecha o arriba. Arriba solo mientras no haya barra superior; con ella vuelve abajo. Los iconos no giran, la hora va en dos líneas y nombres, menús y miniaturas salen hacia el centro.
   - Con `dock_reserve` las ventanas maximizadas le dejan lugar. No reserva si se oculta solo ni en la copia de prueba. El lugar no cambia al abrir aplicaciones.
2. **Anclados.** Leer los accesos de Windows en orden, aplicar las preferencias locales y sumar las aplicaciones abiertas. Al pasar el puntero se muestra el nombre. Un punto significa una ventana, una línea corta varias y la línea de acento marca la activa.
3. **Ajustes.** Cristal, Material y Minimal; claro, oscuro, como Windows o por horario; color del fondo, hasta cinco colores sacados de él, cinco de fábrica o uno propio. Los botones guardan al pulsarlos. Los deslizadores aplican la medida durante el arrastre y guardan al soltar; Esc o perder el foco devuelve el valor guardado. Ante un error durante la edición conservar los últimos valores válidos y marcar el logo. Si hay un error al iniciar, usar la última copia válida o la plantilla y marcar el logo. Desde Personalización se puede revisar el error, editar el archivo, recuperar la copia o empezar de nuevo.
   - Personalización ocupa 760 × 600 unidades, con las secciones a la izquierda y un buscador que salta al ajuste y lo marca un segundo. Escribir en cualquier momento busca.
   - Un punto marca cada ajuste distinto del valor de fábrica; pulsarlo lo devuelve. Cada sección se puede restablecer entera.
   - `Ctrl+Z` y `Ctrl+Y` recorren hasta 20 cambios. Tras restablecer se ofrece Deshacer durante 6 s. Editar el archivo por fuera vacía esa lista.
   - Un ajuste que no se puede usar dice por qué en su misma fila.
   - El número de cada medida se puede escribir pulsándolo. Fuera del rango queda en el extremo.
   - **Temas.** Ocho de fábrica y los propios. Pasar el puntero por una tarjeta lo muestra en todo VEIL; pulsarla lo guarda; irse lo devuelve. Todo el texto se lee a 4,5:1 o más sobre la capa del tema, con una ventana blanca o negra detrás: lo que no llega se corrige al cargarlo.
   - **Compartir.** Exportar escribe un `.veiltema` sin anclados, pantallas ni rutas. Importar admite hasta 64 KB, rechaza cualquier clave que no sea de aspecto, muestra antes y después con la lista de diferencias y no aplica nada hasta aceptar.
   - **Perfiles.** Impulso, Cristal, Concentración, Táctil y los propios. Cambian aspecto, medidas, módulos y comportamiento; conservan anclados, orden, atajos, pantallas, iconos, nombres y la barra de Windows. Al cambiar se nombra lo que se modificó.
   - **Iconos y nombres.** Cada aplicación admite un PNG, JPG, BMP o ICO y un nombre. VEIL guarda una copia de 256 píxeles en `iconos/` y no recuerda la ruta original. Sin archivo vuelve el de Windows. Un color y Con placa se aplican a todos los iconos del dock.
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
   - Personalización y Fondos comparten el centro del área útil del monitor de origen, incluso al cambiar de página.
   - `usb` abre el diálogo de extracción segura de Windows; el clic derecho abre la configuración de USB. El diálogo requiere que la persona elija el dispositivo.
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
   - **Texto.** `text_scale` se multiplica por el tamaño de texto de Windows y agranda el panel o el menú entero. Si no entra en la pantalla, Personalización se acorta y se desplaza antes de achicar la letra.
12. **Música.** Prioridad para la sesión elegida, la que empezó a sonar más recientemente y la actual de Windows. La tarjeta conserva la sesión al cambiar la reproducción en otra aplicación. Si desaparece muestra «Nada en reproducción» tres segundos. Los botones dependen de las capacidades publicadas. El avance se confirma al soltar, Esc cancela. El volumen corresponde a la aplicación y la rueda lo cambia en pasos del 2 %. Títulos, artistas y portadas permanecen en memoria.
13. **Menús.** Propios de VEIL para aplicación, fondo del dock, logo, barra, música, sonido y reloj. Salen junto al control pulsado, dentro de su monitor y sin tapar el dock.
   - Flechas, Inicio, Fin, Enter, Esc y la primera letra de cada fila. Se cierran al perder el foco o al cerrarse la aplicación.
   - El menú del fondo del dock se abre con clic derecho en los extremos o en el separador.
   - Cerrar todas, reiniciar y apagar piden confirmación en la misma fila durante 4 s.
   - `Ctrl + K` desde cualquier panel busca entre las acciones de VEIL.
   - Los recientes llegan de Windows en otro hilo, hasta ocho, y nunca mueven la fila señalada. Se respeta la preferencia de Windows que los apaga.
   - Se pueden ocultar, reordenar y sumar filas propias que abren un programa, sin argumentos. «Personalizar este menú…» está siempre.
14. **Ayudas y estados.** Realce de 90 ms al pasar el puntero y un tono más al pulsar. Todo botón de panel o barra que solo tenga icono muestra su nombre y su atajo a los 320 ms. Los objetivos de los paneles miden al menos 32 unidades de alto, también con densidad compacta, y 44 con `touch`.
15. **Fondos.** Página de 760 × 600 con Imágenes, Escenas y Presentación. VEIL lee la imagen de cada pantalla al abrirla y no la cambia hasta «Aplicar».
   - Elegir una imagen pinta VEIL con sus colores sin tocar el escritorio ni la configuración. Esc, Atrás o cerrar el panel devuelven el aspecto anterior.
   - En una pantalla o en todas, con los seis ajustes de Windows. Desenfocar y oscurecer usan una copia en `cache/`; el original no se modifica.
   - **Volver al que tenía** está siempre a la vista. Antes del primer cambio se guarda la imagen de cada pantalla, el ajuste y la presentación en `copias/fondo-original.toml`. Si la persona cambia el fondo desde Windows y después desde VEIL, se guarda el nuevo.
   - Windows mantiene la presentación de fotos aunque VEIL esté cerrado. Si hay MP4, M4V o WebM hasta tres niveles de subcarpetas, VEIL da prioridad a esos videos en la escena Video y guarda la carpeta activa en `scenes.playlist`. El cambio según la hora, hasta cuatro momentos, lo hace VEIL. Aplicar una imagen a mano apaga el horario.
   - Miniaturas de las imágenes visibles, con dos hilos como máximo. Una imagen que Windows no puede abrir lo dice en su tarjeta.
   - Si otro programa dibuja el escritorio, como LiveWall, se avisa y no se enciende ninguna escena. Verla en una ventana sigue siendo posible.
   - La copia aislada nunca cambia el fondo.
16. **Escenas.** Páginas HTML detrás de los iconos, en `veil-scene.exe`. Ocho de fábrica y las propias. [Cómo hacer una](../ESCENAS.md).
   - La primera vez se prueba 15 s detrás de los iconos y se quita sola. Queda encendida solo si la persona contesta que sí. **Escritorio limpio** es la alternativa: tapa los iconos.
   - Antes de encenderla se ve qué recibe. Nunca recibe el teclado ni sale a la red. Clics y ritmo del sonido se encienden aparte.
   - Se detiene en cada pantalla tapada en más del 95 % de su área útil y se cierra al minuto. Se cierra enseguida con algo a pantalla completa, ahorro de energía, sesión bloqueada, pantalla apagada o conexión remota. Con batería se detiene, baja a 15 cuadros o sigue, según `battery`.
   - Con el movimiento reducido se muestra `vista.jpg` quieta.
   - Por encima del 15 % de la placa de video durante 30 s baja los cuadros y avisa una vez. A la tercera falla en un minuto queda apagada.
   - Borrar una escena propia la manda a la Papelera. Importar una con el mismo identificador hace lo mismo con la anterior.
   - Sin WebView2 las escenas no se encienden, se explica y se ofrece la página de Microsoft. VEIL no lo descarga.
17. **Widgets.** Recuadros sobre el escritorio, siempre debajo de las ventanas y sin aparecer en `Alt + Tab`. Hasta 40, en una grilla de celdas de 88 unidades por pantalla. De fábrica no hay ninguno.
   - Once: Reloj, Calendario, Música, Sistema, Batería, Notas, Tareas, Accesos, Fotos, Cuenta atrás y Escena. En chico, mediano o grande; la escena usa celdas libres, de 2 × 1 a 16 × 10.
   - Con `Win + D` siguen a la vista y al volver las ventanas quedan otra vez debajo.
   - No toman el teclado hasta que se pulsa para escribir. Esc termina. Lo escrito se guarda a los 500 ms, y siempre al salir de la nota, bloquear o cerrar.
   - Si falta la pantalla de un widget, o su celda está ocupada, se muestra en el hueco más cercano sin cambiar lo guardado: al volver la pantalla vuelve solo.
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
   - Si se cierra VEIL o su auxiliar por cualquier motivo, el otro devuelve la barra enseguida. Si se cierran los dos a la vez, vuelve al abrir VEIL o con `Restaurar barra.cmd`.
27. **Instalar, actualizar y quitar.** `VEIL-<versión>.exe`, sin permisos de administrador, o la carpeta portable.
   - Copia en `%LOCALAPPDATA%\Programs\VEIL`, crea el acceso del menú Inicio y la entrada de Aplicaciones instaladas. Si encuentra una copia en uso con sus ajustes, ofrece traerlos y no toca el original.
   - Actualizar pide a la copia abierta que salga, sin forzarla, y cambia los archivos por nombre: si algo falla, queda la versión anterior. Una versión más vieja pide confirmación.
   - Quitar devuelve la barra de Windows antes que nada y conserva los ajustes, salvo que se marque lo contrario. Solo borra lo que VEIL copió.
   - **Abrir con Windows** es un acceso en la carpeta de Inicio, y solo si la persona lo acepta. Se pregunta una vez, el segundo día.
   - No hay actualizaciones automáticas ni firma. `SHA256.txt` permite comprobar el archivo.
28. **Bienvenida.** La primera vez, cuatro pasos que se pueden saltear: estilo, aplicaciones, barra de Windows y atajos. Nada cambia en Windows hasta aceptarlo. Se vuelve a ver desde Avanzado. Tras actualizar, una tarjeta cuenta hasta tres novedades, una sola vez.
29. **Teclado y lector de pantalla.** `Ctrl + Alt + F6` entra en la barra; otra vez, o Tab, pasa al dock. Flechas, Enter, tecla Menú y Esc, que devuelve el foco a la ventana anterior.
   - La barra, el dock, los paneles, los menús, el buscador y los widgets publican nombre, tipo, estado y acción de cada control por UI Automation. Sin un lector abierto no se publica nada.
   - Con contraste alto se usan los colores del sistema y el estado apagado se distingue por el contorno.
   - **Límites.** Los widgets se operan desde el lector, pero no toman el foco del teclado. El lienzo de «Mover y ordenar» y la vista de reposo no se exponen.
30. **Privacidad.** Una página con cada cosa que VEIL lee, dónde queda y su interruptor. **Apagar todo** detiene las ocho a la vez. Nada sale del equipo: no hay cuenta, medición de uso ni conexión propia.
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

## Configuración

La versión 0.2 cambia el formato de 0.1. Usar la plantilla del repositorio; `scheme` se reemplaza por `style`. Los tamaños del dock, la barra y los paneles se multiplican por el DPI del monitor. El tamaño solicitado se reduce para que quepan las aplicaciones, con desplazamiento si todavía no caben.

| Clave | Valores |
|---|---|
| `language` | `en` o `es`. Por defecto `en`. |
| version | 2. Los archivos sin versión se migran con una copia en copias/. Los números fuera del rango se acotan con aviso. |
| `size`, `gap`, `margin`, `radius` | 18–72, 0–32, 0–180, 0–80. `margin` es la distancia real al borde del dock. |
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
| `icon_style` | `original`, `mono` o `plate`. |
| `bar_gap` | Aire entre módulos de la barra, 0–16. Por defecto 8. |
| `profile` | Último perfil elegido. Informativo. |
| `[icons]`, `[names]` | Identificador de aplicación a archivo de `iconos/` y a nombre propio. |
| `sync_taskbar`, `motion`, `clock`, `auto_hide`, `bar` | Booleanos. `auto_hide` está activo de fábrica para el dock. `zoom = 1.0` desactiva la ampliación. |
| `monitor` | Índice desde cero; si falta el monitor se usa el principal |
| `replace_taskbar` | `false` por defecto. `true` oculta la barra de Windows durante la sesión con restauración mediante auxiliar. |
| `tray` | Leer los iconos de la bandeja de Explorer. Por defecto `true`. En `false` el botón abre la de Windows. |
| `reserve_bar`, `all_displays` | Reserva superior de VEIL y barra superior por pantalla. Por defecto `true` y `false`. |
| `seconds`, `widgets` | Segundos en barra superior y acceso a Widgets en Sistema. Por defecto `false` y `true`. |
| `bar_left`, `bar_center`, `bar_right` | Módulos de cada zona, en orden: `inicio`, `buscar`, `sistema`, `titulo`, `musica`, `ventanas`, `reloj`, `hora2`, `idioma`, `red`, `sonido`, `bateria`, `recursos`, `bandeja`, `ajustes`, `separador`, `espacio`, `texto`. |
| `bar_text`, `second_zone` | Texto del módulo fijo y zona horaria de Windows de la segunda hora. Vacíos por defecto. |
| `[menus]` | `density` (`compact`, `normal`, `wide`: filas de 28, 34 y 42), `icons`, `shortcuts`, `delay` de 0 a 600 ms y `radius` de 0 a 24, o −1 para el del tema. Una tabla por menú guarda lo oculto y el orden; `[[menus.custom]]`, las filas propias. |
| `[modules]` | Por módulo: aspecto (`icon`, `text`, `both`) y acción de cada clic y de la rueda. |
| `[displays]` | Módulos propios de una pantalla. Sin tabla usa los generales. |
| `alignment` | `left`, `center` o `right` para el dock. De costado, arriba, centro o abajo. |
| `group_windows`, `touch` | Agrupar ventanas por aplicación y tamaño mínimo de 48 unidades para iconos táctiles. Por defecto `true` y `false`. |
| [hotkeys] | Tabla de acción a combinación. vista.general usa Ctrl+Alt+O, veil.atajos usa Ctrl+Alt+/ y veil.entrar usa Ctrl+Alt+F6. Se migra overview_hotkey y la copia de prueba desactiva todos los atajos. |
| `[search]` | `history`, `files`, `clipboard` y `switcher` (booleanos; de fábrica `true`, `true`, `false` y `false`), `web` (`google`, `duckduckgo`, `bing` o `brave`), `skip_folders` (rutas absolutas) y `skip_apps` (nombres de programa). |
| `[launcher]` | `flower` (`launcher`, `overview` o `settings`), `style` (`card`, `full` o `list`), `position` (`center`, `dock` o `corner`), `columns` 4–10, `icon` 32–96, `width` 480–1200, `height` 400–900, `labels`, `recent` y `letters`. `[[launcher.groups]]` guarda las carpetas con `name` y `apps`. |
| `[wallpapers]` | `folders` y `files` (rutas que solo se leen), `blur` 0–100, `dim` 0–90, `colors`, `slides` (carpeta de la presentación), `minutes` 1–240, `shuffle` y `schedule`. `[[wallpapers.times]]` lleva `at` (`HH:MM`) y `file`, hasta cuatro. |
| `[scenes]` | `active` (identificador o vacío), `desktop` (permitirlas en el escritorio; de fábrica `true`), `battery` (`pause`, `slow` o `run`), `place` (`ask` hasta la primera prueba, `icons` o `bottom`), `clicks`, `spectrum` y `screens` (vacío es en todas). `[scenes.options.<escena>]` guarda solo lo que difiere de su ficha. |
| `show_desk` | Mostrar los widgets. Por defecto `true`. |
| `[[desk]]` | Un widget por tabla: `id` propio, `kind` (`clock`, `calendar`, `music`, `system`, `battery`, `notes`, `tasks`, `links`, `photos`, `count` o `scene`), `screen` (vacío es la del dock), `cell`, `size` (`small`, `medium`, `large`; la escena, `4x3`) y `options` con lo que difiere de fábrica. |
| `[rest]` | `idle` 0–60 minutos (0 es nunca), `lock` (`never`, `after` o `now`; de fábrica `after`), `grace` 0–60 s, `background` (`wallpaper`, `color`, `folder` o `scene`), `folder`, `scene`, `blur` y `dim` de 0 a 1, `blocks` (`hora`, `fecha`, `musica`, `notas`, `bateria`), `note`, `layout` (`center`, `left` o `corner`) y `screens` (`all`, `main` o `black`). |
| `[quick]` | `tiles`, mosaicos a la vista en orden, y `wide`, los que ocupan el doble: `wifi`, `bluetooth`, `oscuro`, `despierto`, `avisos`, `temporizador`, `mezclador`, `espacios`, `avion`, `nocturna`, `salida`, `transmitir`, `pantalla` y `energia`. |
| `[osd]` | `on`, `always`, `place` (`bottom`, `top` o `corner`), `style` (`bar`, `circle` o `number`) y `size` 0,8–1,6. De fábrica `true`, `false`, `bottom`, `bar` y 1. |
| `[notices]` | `on`, `hide` (texto oculto hasta pasar el puntero) y `count` (cantidad en el dock). De fábrica `false`, `false` y `true`. |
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
| `arranques.toml`, `veil.log` | Inicios recientes, para el modo seguro, y fallos sin contenido personal |
| `escenas/` | Una carpeta por escena propia o importada |
| `cache/fondos/` | Miniaturas y copias desenfocadas. Se puede borrar |
| `cache/webview/` | Datos del navegador de las escenas, separados de Edge |
| `notas/` | Un `.txt` por nota y por lista de tareas. Quitar el widget no los borra |
| `VEIL reposo.scr` | Copia de VEIL como protector de pantalla, si se preparó |
| `copias/fondo-original.toml` | El fondo anterior al primer cambio |
| `iconos/` | PNG de 256 píxeles de los iconos elegidos. Se conservan al volver al de Windows, para poder deshacer |

El TOML se relee cada dos segundos, salvo durante el arrastre de un deslizador o mientras se prueba un tema. Los campos `bar_*` son opcionales en configuraciones anteriores. Los anclados locales adicionales se conservan al restaurar el orden de Windows. Una aplicación desanclada sigue visible mientras tenga ventanas abiertas.

## Pruebas manuales pendientes

Lo que falta comprobar con la persona o con otro equipo está en [Recorrido](ROADMAP.md), en cada versión. Lo principal: instalación, actualización y desinstalación reales, Narrador, dos monitores con escalas distintas, una suspensión de verdad y tres juegos a pantalla completa.
