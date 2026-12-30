# VEIL · 72 tareas para pasar del dock al escritorio

**Actualización 0.4:** el diagnóstico inferior corresponde a 0.2. Consultar el [inventario adicional de la barra](BARRA-WINDOWS.md) para el estado de la integración actual y los límites de sustitución.

Base revisada: `b17b4d5` (0.2). [Referencias visuales y técnicas](REFERENCIAS.md) · [Plan de entregas](ROADMAP.md) · [Contrato actual](SPEC.md)

Son tareas abiertas. **Parcial** indica una base en el código; **Falta**, una función sin implementar; **Investigar**, una decisión que requiere prototipo. Una prueba técnica puede concluir que se necesita una alternativa. Cada fila indica qué demostrar antes de cerrarla.

- **P0:** recorrido inicial y fiabilidad necesaria para usarlo a diario.
- **P1:** integración del escritorio después de validar el recorrido.
- **P2:** ampliaciones opcionales. No deben bloquear ni activar servicios en el perfil básico.

## Diagnóstico de la versión actual

| Lo que v0.2 permite | Lo que sigue faltando |
|---|---|
| [Seleccionar un monitor y consultar el escritorio](https://github.com/danro-dev/veil/blob/b17b4d5/src/main.rs#L498) | El temporizador principal se programa a 500 ms. Hoy la visibilidad depende de `IsZoomed` y de una comparación exacta del rectángulo. Sin modelo de espacios, una ventana oculta puede desaparecer de la vista. |
| [Encontrar aplicaciones y ventanas](https://github.com/danro-dev/veil/blob/b17b4d5/src/panel.rs#L264) | Dos listas separadas, coincidencia de texto literal, siete filas y deduplicación de apps por nombre. No hay entrada global, miniaturas, destino por espacio ni seguimiento de la selección por identidad. |
| [Activar controles](https://github.com/danro-dev/veil/blob/b17b4d5/src/panel.rs#L329) | «Wi-Fi» y «Sonido» abren Configuración. [Los botones de reproducción envían teclas multimedia](https://github.com/danro-dev/veil/blob/b17b4d5/src/main.rs#L372). Falta presentar el estado y operar sobre una sesión concreta. |
| [Leer anclados](https://github.com/danro-dev/veil/blob/b17b4d5/src/shell.rs#L159) y [agrupar ventanas](https://github.com/danro-dev/veil/blob/b17b4d5/src/shell.rs#L210) | La prueba local de 25 anclados es un caso de éxito; quedan abiertos los perfiles del navegador, apps web y cambios de formato de Explorer. |
| [Ampliar iconos](https://github.com/danro-dev/veil/blob/b17b4d5/src/dock.rs#L70) y [colorear superficies](https://github.com/danro-dev/veil/blob/b17b4d5/src/theme.rs) | Falta validar el movimiento a velocidad real, organizar una biblioteca de componentes y llevar el lenguaje visual a barra, paneles, menús y avisos. |

## A · Estado del escritorio y estabilidad

| ID | Prioridad · estado | Entrega y prueba de cierre |
|---|---|---|
| A01 | P0 · Parcial | Identificar por separado aplicación, ventana, monitor y proveedor de espacios. Dos ventanas de la misma app conservan títulos, foco y selección al cambiar de orden. |
| A02 | P0 · Investigar | Comparar WinEvent con el sondeo actual. En 30 cambios de foco medir desde el evento hasta el indicador visible; simular un evento perdido y recuperar el estado. |
| A03 | P0 · Parcial | Resolver `.lnk`, AUMID, perfiles y apps web. Probar Chrome normal, otro perfil y una web instalada. Ante ambigüedad ofrecer elección, sin activar una ventana incorrecta. |
| A04 | P0 · Parcial | Cargar iconos, fondo y catálogo fuera de la interacción crítica. Desconectar una ruta de acceso directo; debe poder cerrarse el buscador mientras se resuelve. |
| A05 | P0 · Falta | Recuperar tras suspensión, reinicio de Explorer y cambio de resolución. No duplicar anclados, menús, barras ni suscripciones. |
| A06 | P0 · Falta | Crear banco de medición reproducible: cinco minutos de reposo, 30 cambios de foco, 100 aperturas de panel. Registrar CPU global, memoria, tiempos p50/p95 y objetos GDI antes/después. |

## B · Teclado, foco y acciones

| ID | Prioridad · estado | Entrega y prueba de cierre |
|---|---|---|
| B01 | P0 · Falta | Atajo global configurable para la vista general. Si otra app ya lo usa, mostrar el conflicto, conservar el anterior y permitir reasignarlo. |
| B02 | P0 · Falta | Catálogo único de acciones con nombre, icono, atajo y disponibilidad. Elegir «Buscar ventana» desde barra, teclado o menú debe abrir el mismo estado. |
| B03 | P0 · Parcial | Recordar ventana y monitor de origen. `Esc` devuelve el foco al editor; confirmar un resultado lo entrega al destino. Si el origen se cerró, no reabrirlo. |
| B04 | P0 · Parcial | Flechas, Tab, Mayús+Tab, Enter y Esc con foco visible. Completar búsqueda, selección, ajustes y salida sin mouse y sin atrapar el teclado. |
| B05 | P1 · Falta | Ayuda contextual de atajos generada desde las acciones. Remapear una tecla y comprobar que cambia también en la ayuda. |
| B06 | P1 · Falta | Modo de movimiento y tamaño con indicador. Las flechas actúan solo durante el modo; `Esc`, pérdida de foco y desconexión del gestor lo cancelan. |

## C · Vista general y espacios

| ID | Prioridad · estado | Entrega y prueba de cierre |
|---|---|---|
| C01 | P0 · Falta | Sustituir la lista inicial por una vista espacial del monitor activo. Con editor, terminal y dos navegadores se reconoce qué ventana estaba activa y dónde estaba cada una. |
| C02 | P0 · Investigar | Registrar miniaturas DWM únicamente mientras se necesitan. Probar dos ventanas de Chrome, una minimizada y una sin captura. Mostrar título e icono si falla; liberar al cerrar. |
| C03 | P0 · Falta | Escribir directamente sobre la vista general activa la búsqueda. Borrar el texto recupera la disposición y la selección anteriores. |
| C04 | P0 · Investigar | Distinguir monitor, escritorio virtual de Windows y espacio del gestor. Detectar capacidades reales; sin proveedor, identificar el monitor y el escritorio actual sin inventar números. |
| C05 | P1 · Falta | Representar espacios disponibles, ocupados, urgentes y activos por monitor. La barra y la vista general reflejan el mismo evento, incluso si el cambio se originó fuera de VEIL. |
| C06 | P1 · Parcial en 0.15: disposiciones y espacios guardados; falta arrastrar desde la vista general | Arrastrar una ventana a otro monitor o espacio compatible. Mostrar destino válido, permitir cancelar y esperar confirmación antes de retirarla del origen. |

## D · Mosaico y reglas

| ID | Prioridad · estado | Entrega y prueba de cierre |
|---|---|---|
| D01 | P0 · Investigar | Probar GlazeWM opcional en lectura. Comparar estado inicial y eventos con la pantalla. Detenerlo y reiniciarlo: VEIL sigue funcionando solo y recupera el estado una vez. |
| D02 | P1 · Investigar | Probar disposición principal + pila con editor, terminal y documentación. Cambiar la proporción, intercambiar principal y restaurar geometría. Documentar si lo resuelve el gestor o VEIL. |
| D03 | P1 · Falta | Foco e intercambio direccional. Probar dos monitores desalineados y una ventana flotante. Sin candidato, conservar el foco. |
| D04 | P1 · Parcial en 0.15: reglas por aplicación, hora, pantallas, batería y red, sin clase ni título | Reglas por ejecutable, clase y título con vista previa. Enviar el editor a «Código» y dejar flotante el diálogo Guardar; deshacer sin perder ventanas. |
| D05 | P1 · Falta | Pausar el mosaico por app o sesión. Excluir juegos, elevación, diálogos modales y ventanas de VEIL; al reanudar, evitar dos gestores simultáneos. |
| D06 | P2 · Investigar | Evaluar división recursiva, columnas desplazables y terminal temporal. Probar cada patrón con cinco ventanas, salida a pantalla completa y retorno al foco previo. |

## E · Barra, área útil y monitores

| ID | Prioridad · estado | Entrega y prueba de cierre |
|---|---|---|
| E01 | P0 · Investigar | Modo reservado mediante AppBar y modo superpuesto explícito. Maximizar el navegador sin tapar pestañas; cerrar VEIL y recuperar toda el área útil. |
| E02 | P0 · Parcial | Abrir paneles en el monitor de invocación y escalar texto, controles y zonas de clic. Validar 100/125/150/200 %, monitor izquierdo con X negativa y desconexión en caliente. |
| E03 | P1 · Falta | Una barra configurable por pantalla con zonas izquierda, centro y derecha. Al desconectar una pantalla, conservar la configuración al volver a conectarla. |
| E04 | P1 · Parcial | Módulos reordenables: espacios, aplicación, multimedia, sistema y hora. En 1366 px, ocultar primero los de menor prioridad sin desplazar el centro. |
| E05 | P1 · Falta | Clic, rueda y botón central por módulo. Cambiar volumen sobre audio y actuar sobre reproducción sin quitar foco al editor ni enviar la rueda al fondo. |
| E06 | P2 · Investigar | Bandeja de sistema: inventariar lo que permiten las APIs públicas, comprobar menú y accesibilidad. Mantener acceso a la bandeja de Explorer si no hay soporte completo. |

## F · Dock de uso diario

| ID | Prioridad · estado | Entrega y prueba de cierre |
|---|---|---|
| F01 | P0 · Parcial | Estabilizar clic y ampliación con 25 anclados. Barrer rápido, invertir dirección y pulsar en ambos extremos; verificar que se activa el objetivo visual. |
| F02 | P0 · Parcial | Ocultar por solapamiento real: hecho en 0.6.1 con tiempos fijos. Falta que el retardo y la zona de revelado sean configurables. Probar ventana restaurada, maximizada, F11, video y juego; no interceptar clics al ocultarse. |
| F03 | P1 · Falta | Miniaturas al mantener el cursor con retardo ajustable. Cruzar del icono al panel sin perderlo; elegir, cerrar con confirmación de la aplicación o cancelar. Reutilizar C02. |
| F04 | P1 · Parcial | Arrastre con hueco, destino marcado, desplazamiento al borde y cancelación. Persistir solo al soltar; reordenar VEIL sin escribir en la barra de Windows. |
| F05 | P1 · Falta | Posición izquierda, abajo o derecha, alineación y magnificación independiente. Probar bordes con pantalla contigua sin saltos de monitor. |
| F06 | P1 · Parcial | Separar ancladas, abiertas y recientes opcionales. Indicadores distintos para activa, minimizada, varias ventanas y atención; reconocibles sin depender del color. |

## G · Lanzador y búsqueda

| ID | Prioridad · estado | Entrega y prueba de cierre |
|---|---|---|
| G01 | P0 · Parcial | Mezclar ventanas, aplicaciones y acciones, etiquetando «Cambiar a» y «Abrir». Con dos Chrome abiertos, elegir uno no lanza una tercera instancia. |
| G02 | P0 · Parcial | Conservar el resultado por identidad. Cerrar una ventana mientras se navega con flechas; Enter no debe activar la que heredó su índice. |
| G03 | P1 · Hecho en 0.12 | Búsqueda tolerante a espacios, acentos, iniciales y errores. Probar `cod`, `vsc`, `calculadora` y una consulta sin resultados con alternativas útiles. |
| G04 | P1 · Hecho en 0.12 | Indexar Inicio y apps empaquetadas, actualizar al instalar/desinstalar. Preservar aplicaciones homónimas de rutas distintas con una etiqueta diferenciadora. |
| G05 | P1 · Hecho en 0.12 | Prefijos para acciones, cálculo local y emojis. `=12*8` muestra 96; Enter copia el resultado. El texto ordinario no se ejecuta como comando. |
| G06 | P2 · Hecho en 0.12 | Proveedores opcionales de archivos y portapapeles. Alcance explícito, pausa, borrado y exclusiones. El perfil predeterminado no registra el portapapeles. |

## H · Centro de control y multimedia

| ID | Prioridad · estado | Entrega y prueba de cierre |
|---|---|---|
| H01 | P1 · Hecho en 0.15; falta probarlo con el teclado físico | Volumen y silencio reales mediante Core Audio. Mover el control de VEIL, usar el teclado físico y comprobar que ambos muestran el mismo valor. |
| H02 | P1 · Cerrado en 0.15: Windows no ofrece una vía pública; se abre su configuración | Identificar dispositivos de salida y entradas disponibles. Desenchufar auriculares, actualizar nombre y disponibilidad; si el cambio requiere Windows, indicarlo. |
| H03 | P1 · Parcial | Tarjeta de sesión multimedia con portada, título, progreso y acciones compatibles. Con dos reproductores, controlar el elegido y ocultar acciones no admitidas. |
| H04 | P1 · Hecho en 0.15 para el panel; falta probar un monitor externo | Brillo por pantalla. Diferenciar panel integrado y monitor externo; si no se puede ajustar, deshabilitar el deslizador y explicar el motivo. |
| H05 | P1 · Hecho en 0.15; en 1.1 se conecta y vincula Bluetooth desde VEIL; falta probarlo con aparatos reales | Wi-Fi, Bluetooth y batería con estado comprobable. Diferenciar «Conectado», «Sin permiso» y «Abrir ajustes». No mostrar como interruptor un enlace. |
| H06 | P1 · Hecho en 0.15 | Indicador temporal de volumen y brillo. Varias pulsaciones actualizan una sola superficie, respetan pantalla completa y no cambian el foco. |

## I · Paneles laterales y herramientas

| ID | Prioridad · estado | Entrega y prueba de cierre |
|---|---|---|
| I01 | P1 · Parcial | Separar ajustes persistentes, controles rápidos y utilidades laterales. El reloj abre el panel junto al reloj; cambiar el volumen no presenta la configuración del dock. |
| I02 | P1 · Falta | Calendario local desde la fecha, con inicio de semana configurable, mes anterior/siguiente y retorno a hoy. Probar cambio de año sin servicios externos. |
| I03 | P1 · Hecho en 0.15 sin empaquetar; falta probar el acceso denegado | Historial de notificaciones mediante capacidad y consentimiento. Probar acceso denegado, revocado y permitido; documentar si exige empaquetado. |
| I04 | P1 · Hecho en 0.15 | Agrupar avisos por aplicación, ocultar contenido sensible y respetar silencios. Evitar avisos duplicados con Windows. Depende de I03. |
| I05 | P2 · Notas y tareas hechas en 0.14 como widgets; falta la captura | Panel izquierdo desacoplable con notas, tareas y herramientas de captura. Cerrar y reabrir sin perder una nota; cancelar la selección de región sin guardar imagen. |
| I06 | P2 · Investigar | Traductor, OCR y asistente opcional con proveedor local. Mostrar qué contenido se comparte; sin proveedor o permiso, no enviar capturas ni texto. |

## J · Temas, movimiento y calidad visual

| ID | Prioridad · estado | Entrega y prueba de cierre |
|---|---|---|
| J01 | P0 · Parcial | Unificar roles de fondo, superficie, texto, acento, borde, selección, alerta y desactivado. Validar texto normal ≥4,5:1 y controles esenciales ≥3:1 sobre la composición final. |
| J02 | P0 · Parcial | Estados normal, hover, pulsado, foco, seleccionado, desactivado y error. Comparar logo, pestañas, acciones y menú contextual en claro y oscuro, con teclado y mouse. |
| J03 | P1 · Parcial | Definir escalas de tipografía, espaciado, radios, elevación y densidad. Eliminar cortes en español con texto largo y escala 150 %. |
| J04 | P1 · Parcial | Curvas y tiempos por familia: foco, paneles, reordenado y ampliación. Interrumpir una transición debe conservar posición; respetar movimiento reducido de Windows. |
| J05 | P1 · Parcial | Desenfoque real con composición: hecho en 0.7 sin cambiar el dibujo, con CPU/GPU medidas y fondo sólido de reserva. Falta decidir si la animación también pasa a composición y medir el consumo con batería. |
| J06 | P1 · Hecho en 0.11 | Prototipar Impulso, Cristal y Concentración de la [galería](REFERENCIAS.md). Cada perfil cambia disposición, densidad y gestos además del color; restaurar el anterior con un clic. |

## K · Personalización y extensiones

| ID | Prioridad · estado | Entrega y prueba de cierre |
|---|---|---|
| K01 | P1 · Parcial | Editor visual con vista previa, aplicar, cancelar y deshacer. Cambiar radio, tamaño y separación sin sobrescribir el perfil hasta confirmar. |
| K02 | P1 · Parcial | Configuración versionada y migración desde v0.1/v0.2. Hacer copia antes de migrar, mostrar campo y línea del error y ofrecer volver al último archivo válido. |
| K03 | P1 · Falta | Importar y exportar temas declarativos. Revisar diferencias y rechazar rutas personales, anclados, comandos o secretos incluidos en un tema. |
| K04 | P1 · Falta | Sustituir iconos por aplicación, variantes clara/oscura y opción monocroma. Si falta un recurso, volver al icono de la Shell sin romper el anclado. |
| K05 | P2 · Hecho en 0.13, falta probarlo en el escritorio real | Galería de fondos con paleta previa y opción de bloquear acento. Probar LiveWall, fondo estático y archivo ausente sin parpadeo ni bloqueo del escritorio. |
| K06 | P2 · Hecho en 0.13 para escenas HTML y en 0.14 para widgets | Contrato de módulos con parámetros, eventos y permisos. Desactivar un módulo fallido sin reiniciar la barra ni perder los demás. |

## L · Accesibilidad, recuperación y distribución

| ID | Prioridad · estado | Entrega y prueba de cierre |
|---|---|---|
| L01 | P0 · Hecho en 1.0 | Salida y recuperación independientes del dock. Con el dock oculto o fuera de pantalla, abrir modo seguro, restablecer posición y salir sin tocar Explorer. |
| L02 | P0 · Parcial | Ejecutar sin elevación y convivir con RustyFiles, Explorer y juegos. Comprobar que al salir no quedan zonas reservadas, atajos ni superficies invisibles. |
| L03 | P1 · Hecho en 1.0, falta el recorrido con Narrador | Exponer nombres, roles, estados y acciones a UI Automation. Con Narrador, abrir una app, cambiar de ventana y consultar volumen sin depender del color. |
| L04 | P1 · Hecho en 1.0 | Contraste alto, transparencia reducida y tamaño de texto: hechos. Probar teclado, puntero grande y pantallas de altura limitada sin perder «Salir». |
| L05 | P1 · Hecho en 1.0 | Diagnóstico local exportable sin títulos de ventanas, rutas privadas ni capturas por defecto. Incluir versiones, DPI, proveedor activo y fallos de registro de atajos. |
| L06 | P2 · Hecho en 1.0, falta la cuenta limpia | Distribución portable e instalable, arranque voluntario, licencias y reversión. Probar actualización, restauración y desinstalación en una cuenta limpia. |

## Cuándo marcar una tarea como cerrada

Registrar versión de Windows, monitores/DPI, proveedor, pasos, resultado observado y evidencia. Para interacción, incluir cancelación y pérdida de foco. Para rendimiento, indicar duración y unidades; una muestra breve no acredita el objetivo. Para integraciones opcionales, probar también sin ellas. Usar datos de prueba al compartir capturas.
