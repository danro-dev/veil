# VEIL · Requisitos para sustituir la barra de Windows 11

## Actualización 0.6

- **37 y 39:** el alto deja de ser fijo. La reserva sigue a `bar_height` y a la escala del monitor. Las zonas de clic se comprueban sin solapes en tres formas, tres alturas y cinco combinaciones de ancho y escala. Las medidas de `y=36` de la sección 0.5 corresponden a esa versión.

## Actualización 0.5

Se habilitó el ocultamiento reversible por petición explícita. La plantilla conserva la barra de tareas original hasta activar la opción. La matriz inferior mantiene el historial de 0.3 y 0.4. Ocultar la barra todavía puede impedir el acceso a controles de terceros: `Ctrl+Alt+Mayús+T` recupera la barra de Windows.

- **11, 25, 29, 32, 37 y 39:** selector por ventana, panel de redes propio, controles y calendario compactos, iconos Fluent y área reservada por defecto. Se comprobó la geometría de clic en seis tamaños de 640 a 3840 px.
- **39 y 40:** en la sesión de escritorio de 1920 × 1080, VEIL ocupó `0,0–1920,36`, el área útil fue `0,36–1920,1080` y DWM informó el borde visible de Chrome y otras dos aplicaciones maximizadas en `y=36`. La barra de tareas quedó oculta.
- **22–24 y 42:** subsisten dependencias de Explorer. La recuperación tras fallo simultáneo de ambos procesos exige el archivo de estado y la utilidad de restauración. Pendientes las pruebas de fallo forzado, varias pantallas, permisos Wi-Fi y cambio real de red.

Fuentes: [componentes y comportamientos de Windows 11](https://support.microsoft.com/en-us/windows/experience/personalization/customize-the-taskbar-in-windows), [teclado y grupos](https://support.microsoft.com/en-us/accessibility/windows/keyboard-shortcuts-in-windows), [extensiones de la barra](https://learn.microsoft.com/en-us/windows/win32/shell/taskbar-extensions), [área de notificación](https://learn.microsoft.com/en-us/windows/win32/shell/notification-area), [Shell_NotifyIconGetRect](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shell_notifyicongetrect), [listas de documentos](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-iapplicationdocumentlists).

## Inventario previo a la implementación

La columna de partida describe 0.3. «Externo» indica que Windows u otra aplicación es propietaria de la función. La prueba de cada fila debe repetirse sin depender de hacer clic en la barra de Explorer antes de declarar paridad.

| ID | Función | Partida | Prueba de aceptación |
|---|---|---|---|
| 01 | Inicio | Falta | Abrir desde VEIL; acceder a todas las apps, usuario, apagado y reinicio sin ejecutar una acción irreversible. |
| 02 | Menú avanzado de Inicio | Falta | Acceder a Win+X, Administrador de tareas y Configuración. |
| 03 | Búsqueda del sistema | Parcial | Encontrar apps, documentos y opciones de Windows; distinguir búsqueda local de la del sistema. |
| 04 | Widgets y clima | Externo | Abrir el panel si está instalado y permitir ocultar el acceso si está desactivado. |
| 05 | Vista de tareas | Parcial | Elegir entre vista de VEIL y Win+Tab. |
| 06 | Escritorios virtuales | Falta | Crear, cambiar, mover ventanas y cerrar desde la vista de Windows sin perder el foco; comprobar con dos escritorios. |
| 07 | Apps ancladas | Parcial | Conservar orden tras reiniciar, detectar cambios de Explorer, vínculos con parámetros y apps empaquetadas. |
| 08 | Anclar, quitar y ordenar | Parcial | Acciones locales por menú y arrastre, cancelación y restauración del orden. |
| 09 | Estado y agrupación | Parcial | Identificar activa, abiertas, minimizadas, grupos, perfiles y apps web; permitir etiquetas y separar botones. |
| 10 | Lanzamiento | Parcial | Clic, Mayús+clic, clic central, otra instancia y elevación explícita con UAC. |
| 11 | Varias ventanas | Parcial | Ctrl+clic recorre un grupo sin saltar de aplicación; elegir ventana por título. |
| 12 | Controles de ventana | Falta | Minimizar, maximizar, restaurar y solicitar cierre de una o todas sin forzar procesos. Comprobar diálogo de documento sin guardar. |
| 13 | Miniaturas del dock | Parcial | Hover revela vistas DWM del grupo, permite enfocar/cerrar y permanece abierto al cruzar el puntero. |
| 14 | Aero Peek y grupos Snap | Externo | Ver temporalmente una ventana o grupo y recuperar la disposición. |
| 15 | Jump Lists | Externo | Ver tareas, recientes, frecuentes y destinos anclados de cada app. Probar también apps fuera de las primeras diez posiciones. |
| 16 | Acciones de miniatura | Externo | Revisar controles propios publicados por cada app; no confundir con teclas multimedia universales. |
| 17 | Insignias y progreso | Externo | Contrastar contador de mensajes, copia al 50 %, error y pausa con lo publicado por la app. |
| 18 | Solicitudes de atención | Falta | Marcar una app que pide atención y limpiar al enfocar; respetar reducción de animaciones. |
| 19 | Arrastre de archivos | Falta | Activar destino al mantener archivo sobre una app sin soltar; cancelar conserva archivo y ventana. |
| 20 | Compartir ventana | Externo | Validar con una llamada compatible y dejar la decisión en el proveedor de llamada. |
| 21 | Mostrar escritorio | Falta | Ir al escritorio y volver, desde extremo de barra y teclado. |
| 22 | Bandeja visible | Falta | Identificar iconos reales, estados, tooltip, clic y menú original de la app; probar VPN y una app residente. |
| 23 | Desbordamiento | Falta | Acceder a iconos ocultos, decidir cuáles mostrar y actualizar si una app termina. |
| 24 | Hardware y seguridad | Externo | Acceder a USB, expulsión segura, seguridad, sincronización e indicadores de micrófono o ubicación sin falsear el estado. |
| 25 | Red | Parcial; Wi-Fi y modo avión desde VEIL | Distinguir sin conexión, local e Internet. Acceder a VPN. |
| 26 | Volumen y silencio | Parcial | Mostrar porcentaje real. Rueda, clic y cambios con teclado físico se reflejan en ambos sentidos. |
| 27 | Sonido | Parcial | Abrir selector de salida, mezclador por app y micrófono. Validar al cambiar de auriculares. |
| 28 | Energía | Parcial | Batería, cargando, alimentación externa y equipo sin batería; acceso a ahorro energético. |
| 29 | Ajustes rápidos | Parcial; en la 1.1, Bluetooth, brillo, salida de audio y luz nocturna sin salir de VEIL | Accesibilidad, proyección y transmisión todavía abren Windows. |
| 30 | Entrada | Falta | Mostrar distribución activa y cambiar idioma; abrir teclado táctil, emojis y accesibilidad cuando existan. |
| 31 | Fecha y hora | Parcial | Día, mes, hora, segundos opcionales, cambio de fecha y zona horaria. |
| 32 | Calendario | Falta | Hoy, navegación por meses, años bisiestos y acceso al calendario de Windows. |
| 33 | Notificaciones | Externo | Abrir historial, acciones y descarte. No copiar el contenido de alertas sin consentimiento. |
| 34 | Concentración | Externo | Acceder a no molestar, concentración y preferencias de avisos. |
| 35 | Atajos | Parcial | Win, Win+B, Win+T, Win+1…0, Win+Alt+número, Win+A/N, Win+D y Escape; detectar conflictos sin secuestrar atajos. |
| 36 | Accesibilidad | Parcial | Navegación con Tab, Enter y Escape, nombres para Narrador, foco visible, contraste alto y escalado de texto. |
| 37 | Alineación y densidad | Parcial | Extremos/centro, tamaños, etiquetas, orden de módulos y desbordamiento a 1366 px. |
| 38 | Múltiples monitores | Parcial | Una barra por monitor, filtrado de ventanas, DPI mixto, desconexión y reconexión. |
| 39 | Área útil | Falta | Maximizar sin cubrir pestañas ni controles; liberar reservas al salir, sin afectar a otras barras. |
| 40 | Autoocultamiento | Parcial | Mostrar al borde, mantener durante menú, desaparecer en pantalla completa y recuperarse tras juegos. |
| 41 | Táctil y lápiz | Falta | Botones ampliados, teclado en pantalla, gestos y rotación en equipo compatible. |
| 42 | Recuperación | En evaluación | Salida normal, fallo de UI, fallo del auxiliar, reinicio de Explorer, reinicio de sesión y restauración independiente del dock. |

## Resultado de 0.4 por requisito

**No habilitar el reemplazo.** Esta versión quitó el auxiliar experimental y rechaza `replace_taskbar = true`. Windows confirmó que tanto `Shell_TrayWnd` como la barra superior de VEIL están visibles en la sesión local.

| ID | Implementación y evidencia | Qué sigue abierto |
|---|---|---|
| 01–05 | Inicio, menú avanzado, búsqueda, Widgets y vista de tareas se solicitan con atajos del sistema. Se verificó la construcción de combinaciones. | Comprobar apertura y foco reales; Widgets puede estar deshabilitado. |
| 06 | Anterior, siguiente y nuevo escritorio. Win+Tab da acceso a mover y cerrar. | Movimiento directo e identificación de espacios desde VEIL. |
| 07–09 | 25 anclados, 26 aplicaciones e iconos al generar la vista previa. Agrupación opcional, indicador de minimización, título al pasar en modo separado. Prueba de separación por ventana. | Perfiles web, cambios del formato de Taskband, arrastre real y reinicio de sesión. |
| 10–12 | Otra instancia, elevación explícita, ciclo por identidad, submenús de ventana y grupo. El cierre colectivo pide confirmación y usa WM_CLOSE. Prueba de ciclo con reordenamiento. | UAC, aplicaciones de instancia única y diálogos de documentos sin guardar. |
| 13 | Grupo de dos ventanas probado en destino oculto con una miniatura y una minimizada. La vista general registró 3 de 3 miniaturas elegibles. Los registros se liberaron al cerrar. | Verificar cruce de puntero, cierre y repaginación en el escritorio. La captura estática no contiene la composición de DWM. |
| 14 | Windows mantiene Aero Peek y Snap. | Vista temporal de disposición completa y grupos Snap. |
| 15 | Se encontraron 26 botones de aplicación con UI Automation. «Menú» solicita `ShowContextMenu` sobre el botón original. | Validar cada proveedor; faltan listas independientes de Explorer. |
| 16–17 | Los controles de reproducción son generales. En este equipo el ProgressBar observado solo anunció ScrollItem, sin RangeValue. | Controles de miniatura propios, insignias, porcentaje, error y pausa. No inferir progreso del nombre o del color. |
| 18–19 | Marca estática por aviso del shell. OLE con `DROPEFFECT_NONE` y activación al mantener el puntero. Registro y liberación comprobados con una ventana de prueba. | Ensayar aviso real y arrastre desde el Explorador con cancelación. |
| 20 | Depende del proveedor de llamada. | Integración y prueba con una reunión compatible. |
| 21 | Extremo derecho asociado a Win+D. | Probar ida y vuelta con aplicaciones reales. |
| 22–24 | Se leyeron 8 controles visibles, incluidos controles del sistema. Versionado de lista, petición de acción o menú, Win+B, configuración de bandeja, USB y privacidad. | No equivale a ocho iconos de apps. Faltan iconos propios, desbordamiento independiente, cambios de estado de terceros y expulsión validada. |
| 25–30 | Lectura local de conectividad, volumen, batería e idioma. Core Audio para ajustar y silenciar. Atajos y enlaces a Windows para dispositivos y ajustes rápidos. | Cambio de dispositivo, red limitada, equipos sin batería y varias distribuciones. No se cambió el audio del usuario en la prueba. |
| 31–32 | Fecha y segundos opcionales. Calendario propio con navegación y Hoy. Pruebas de mes, cruce de año y bisiestos, incluido 2100. | Cambio de zona horaria durante ejecución. |
| 33–34 | Acceso a Win+N, configuración de notificaciones y concentración. | Historial y acciones siguen a cargo de Windows. |
| 35–36 | Tab, flechas, Enter, Esc, F6 con menú nativo y colores de contraste. Registro de Ctrl+Alt+O correcto; prueba interna de navegación y cierre superada. | Windows conservó el foco anterior en la apertura programática. Faltan atajo físico, Narrador, escalado de texto y proveedor accesible del dibujo personalizado. |
| 37–40 | Alineación, densidad, desplazamiento, barra por pantalla y reserva con AppBar opcionales. Pruebas geométricas de 640 a 3840 px. | Un solo monitor disponible. Reserva desactivada en las pruebas para conservar el área de trabajo. Faltan DPI mixto, juegos, desconexión y orden personalizable de módulos. |
| 41 | Iconos táctiles de 48 unidades como mínimo, acceso al teclado en pantalla y a preferencias de lápiz. | Hardware táctil, gestos, rotación y tamaño de todos los paneles. |
| 42 | Rechazo de `replace_taskbar = true` verificado. Esta versión no modifica la visibilidad de Explorer. | No existe una prueba de recuperación de un reemplazo activo. Requiere entorno aislado y autorización para ocultar la barra. |

## Plan original de 0.4

1. Convivencia segura: bloquear la activación, conservar recuperación y comprobar el estado real de Windows.
2. Entradas del sistema, reloj, calendario, volumen, red y accesos rápidos.
3. Aplicaciones, acciones de grupo, estado, vistas previas, acceso a la bandeja y acciones del sistema.
4. Medir las dependencias de Explorer, probar accesibilidad, múltiples monitores, aplicaciones reales y recuperación. No marcar como resuelto lo que solo abre Configuración.
5. Antes de volver a proponer el reemplazo: evidencia por fila, inventario de excepciones aceptadas y autorización explícita. El código de un atajo o un render estático no acredita una interacción completa.
