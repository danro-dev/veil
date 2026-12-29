# VEIL · Referencias de interacción y diseño

Investigación del 28 de diciembre de 2026 · [Lista de trabajo](BACKLOG.md) · [Orden sugerido](ROADMAP.md)

**La prueba de referencia:** tenés el editor, una terminal y dos ventanas del navegador. Querés consultar documentación, mandar una ventana al otro monitor y volver a escribir. ¿Cuántas veces tenés que soltar el teclado, buscar un icono o reconstruir la disposición? Medir ese recorrido antes y después de cada entrega.

## 1. Galería comentada

Enlaces a capturas originales. Se consultaron documentación y código; no se instalaron ni se compararon en ejecución los proyectos externos.

| Abrir referencia | Qué observar y qué probar en VEIL |
|---|---|
| **end-4 · illogical-impulse**, [portada](https://ii.clsty.link/screenshots/ii-qs.1.jpg) · [galería Quickshell](https://ii.clsty.link/en/general/showcase/) · [02](https://ii.clsty.link/screenshots/ii-qs.2.jpg) · [03](https://ii.clsty.link/screenshots/ii-qs.3.jpg) · [04](https://ii.clsty.link/screenshots/ii-qs.4.jpg) · [05](https://ii.clsty.link/screenshots/ii-qs.5.jpg) | Referencia principal. Comparar escritorio en reposo, vistas abiertas y fondos distintos. Identificar qué queda visible con una app maximizada. Bosquejar las mismas situaciones con las 25 apps ancladas de la prueba local. |
| **Seelen UI en Windows** · [mosaico](https://raw.githubusercontent.com/eythaann/Seelen-UI/master/documentation/images/twm_preview.png) · [buscador](https://raw.githubusercontent.com/eythaann/Seelen-UI/master/documentation/images/app_launcher_preview.png) · [multimedia](https://raw.githubusercontent.com/eythaann/Seelen-UI/master/documentation/images/media_module_preview.png) · [ajustes](https://raw.githubusercontent.com/eythaann/Seelen-UI/master/documentation/images/settings_preview.png) | Contrastar cuánto espacio ocupa cada herramienta y dónde se abre. Probar que el panel que sale del reloj conserve una relación visual con ese botón y no cubra el centro de trabajo. |
| **Color dinámico** · [ejemplo A](https://raw.githubusercontent.com/eythaann/Seelen-UI/master/documentation/images/dynamic_accent_1.png) · [ejemplo B](https://raw.githubusercontent.com/eythaann/Seelen-UI/master/documentation/images/dynamic_accent_2.png) · [ejemplo C](https://raw.githubusercontent.com/eythaann/Seelen-UI/master/documentation/images/dynamic_accent_3.png) | Mantener la misma disposición, cambiar solo el fondo y observar el acento. Hacer la misma prueba con un fondo casi blanco, uno oscuro y uno saturado. El foco debe seguir siendo identificable en escala de grises. |
| **macOS** · [ajustes oficiales del Dock](https://support.apple.com/guide/mac-help/change-desktop-dock-settings-mchlp1119/mac) | Separar tamaño en reposo, ampliación y posición. Probar el primer y último icono, inversión de dirección a mitad de la animación y arrastre entre vecinos ampliados. |
| **Noctalia** · [componentes y ejemplos](https://github.com/noctalia-dev/noctalia-shell) · **YASB** · [catálogo y documentación](https://github.com/amnweb/yasb) | Usar la barra como composición de módulos. Diseñar una barra principal completa y otra para monitor secundario con espacios, hora y audio. Probar cómo se reordenan al faltar batería o sesión multimedia. |

## 2. Qué produce la sensación de Hyprland

| Fuente directa | Comportamiento de referencia | Traducción propuesta a Windows |
|---|---|---|
| [Hyprland: acciones](https://wiki.hypr.land/configuring/core/dispatchers/) y [modos de teclado](https://wiki.hypr.land/configuring/core/binds/submaps/) | Cambiar de foco, mover o redimensionar sin abrir ajustes. Un modo puede redefinir temporalmente las flechas. | Un catálogo de acciones compartido por teclado, buscador y menú. Mostrar el modo activo; `Esc` siempre lo cancela. |
| [Reglas de ventanas](https://wiki.hypr.land/configuring/core/rules/window-rules/) y [de espacios](https://wiki.hypr.land/configuring/core/rules/workspace-rules/) | Una aplicación puede tener destino y comportamiento previsibles. Cada espacio puede usar una disposición distinta. | Perfil «Código»: editor principal, terminal secundaria y diálogos flotantes. Probar las reglas antes de aplicarlas; evitar que dos gestores reubiquen la misma ventana. |
| [Dwindle](https://wiki.hypr.land/configuring/layouts/dwindle-layout/) · [Master](https://wiki.hypr.land/configuring/layouts/master-layout/) · [Scrolling](https://wiki.hypr.land/configuring/layouts/scrolling-layout/) | División recursiva, principal con pila lateral, o columnas desplazables. Son comportamientos distintos. | Prototipar primero principal + pila: tres ventanas, proporción ajustable, intercambio y reversión. Evaluar los demás por separado según soporte del gestor. |
| [Árbol de animaciones](https://wiki.hypr.land/configuring/core/animations/) | Velocidad, estilo y curva por familia de transiciones. | Configurar apertura, cierre, reordenamiento y cambio de foco por separado. Animar superficies propias de VEIL; el movimiento de ventanas ajenas depende del gestor y DWM. |
| [Uso de illogical-impulse](https://ii.clsty.link/en/ii-qs/02usage/) | El lanzador vive dentro del overview. Escribir filtra, arrastrar cambia el destino y los gestos de barra actúan directamente. | Una tecla abre el contexto actual. Escribir encuentra ventanas y apps. `Esc` vuelve exactamente al origen. Reservar la rueda para el módulo bajo el cursor. |
| [Módulos de end-4, revisión consultada](https://github.com/end-4/dots-hyprland/tree/cbd6bd02f80547431d0e68b095f1d3ae4aeab201/dots/.config/quickshell/ii/modules/ii) · [DockApps.qml](https://github.com/end-4/dots-hyprland/blob/cbd6bd02f80547431d0e68b095f1d3ae4aeab201/dots/.config/quickshell/ii/modules/ii/dock/DockApps.qml) | Hay componentes distintos para overview, paneles laterales, indicadores temporales, selector de región, ayuda y fondos. La previsualización participa en la visibilidad del dock. | Definir qué abre, retiene y cierra cada superficie. Si el cursor pasa del icono a la miniatura, el dock debe permanecer visible. |

**Distinción importante:** Hyprland es el compositor y gestor de ventanas. La integración de overview, paneles y lanzador que interesa acá viene en buena parte de end-4. Su propia guía explica que los grupos de espacios se construyen combinando acciones y configuración. En Windows, DWM sigue componiendo el escritorio. Marcar por separado lo que hace VEIL, lo que hace Windows y lo que delegamos.

## 3. Tres direcciones para prototipar

Son propuestas, no temas ya disponibles. Para compararlas, mantener el mismo fondo, cantidad de ventanas, escala y acciones.

| | **Impulso** · referencia principal | **Cristal** · dock protagonista | **Concentración** · teclado |
|---|---|---|---|
| Reposo | Barra con espacios centrados, medio a la izquierda, sistema a la derecha. Dock al borde. | Sin barra permanente. Dock inferior con separadores y estado discreto. | Franja mínima con espacio, app y reloj. Dock oculto. |
| Activación | Vista general con espacios y búsqueda en el centro. Controles a la derecha. | Ampliación vecinal, etiqueta y miniaturas por aplicación. | Buscador con foco inmediato, acciones y atajos visibles. |
| Color | Superficies tonales opacas, acento derivado del fondo. | Transparencia opcional con borde y fondo sólido de reserva. | Alto contraste, un acento y estados que también cambian de forma. |
| Movimiento | El indicador activo se desplaza entre espacios. Paneles nacen en su botón. | Base fija, amortiguación al invertir la dirección, arrastre con hueco visible. | Transiciones breves; movimiento reducido sin desplazamientos. |
| Prueba decisiva | Mover una terminal al segundo espacio sin perder el editor. | Elegir una de dos ventanas de Chrome sin abrir una tercera. | Abrir, buscar, actuar y volver sin usar el mouse. |

**Material para la primera revisión visual:** capturar reposo, foco, hover, arrastre, overview, búsqueda sin resultados, panel de audio y pantalla completa. Repetir a 100 % y 150 %. Grabar también el cambio de dirección del puntero: una imagen estática no permite juzgarlo.

## 4. Viabilidad y límites de Windows

| Decisión a investigar | Evidencia y condición de salida |
|---|---|
| **Modo independiente** | [IVirtualDesktopManager](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-ivirtualdesktopmanager) documenta consultar el escritorio de una ventana, comprobar si está en el actual y mover una ventana a un ID. No ofrece ahí una lista de todos los escritorios ni una orden de activación. Probar permisos y propiedad de ventanas. Sin soporte, mostrar el escritorio actual y agrupar por monitor. |
| **Mosaico opcional** | [GlazeWM: espacios y reglas](https://github.com/glzr-io/glazewm/blob/5709ad0a3c7c386bbc3e38166a865ffc12937515/README.md) y [cliente IPC Rust](https://github.com/glzr-io/glazewm/blob/5709ad0a3c7c386bbc3e38166a865ffc12937515/packages/wm-ipc-client/src/lib.rs). Probar primero en lectura: estado inicial, eventos, desconexión, reconexión sin duplicados. Verificar compatibilidad de versiones y licencia antes de incorporar dependencias. |
| **Alternativa para comparar** | [komorebi](https://github.com/LGUG2Z/komorebi) opera sobre Windows y admite gestión de ventanas. [Revisar su licencia](https://github.com/LGUG2Z/komorebi/blob/master/LICENSE.md), especialmente para uso laboral o distribución. No instalar ni activar dos gestores sobre las mismas ventanas. |
| **Miniaturas** | [DWM](https://learn.microsoft.com/en-us/windows/win32/dwm/thumbnail-ovw) y [registro de miniaturas](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmregisterthumbnail). Probar origen y destino de nivel superior, orden de composición con la ventana por capas de VEIL y liberación al cerrar. Si falla, usar icono y título, nunca intentar eludir protección de captura. |
| **Área útil y eventos** | [AppBar](https://learn.microsoft.com/en-us/windows/win32/shell/application-desktop-toolbars) permite negociar espacio. [WinEvent](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwineventhook) permite reaccionar a eventos. Medir con Explorer y RustyFiles activos. Desregistrar al salir y reconciliar tras reinicio de Explorer. |
| **Atajos** | [RegisterHotKey](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey) puede fallar por conflicto. Mostrarlo y permitir reasignación. No asumir que `Win` o `Win+Tab` están libres ni interceptarlos globalmente. |
| **Audio** | [Core Audio](https://learn.microsoft.com/en-us/windows/win32/coreaudio/endpointvolume-api) ofrece volumen, silencio y eventos. [Sesiones multimedia](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager) expone los reproductores compatibles. Probar dos sesiones y el cambio de auriculares. |
| **Notificaciones** | [UserNotificationListener](https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/notification-listener) exige capacidad declarada y consentimiento. Validar el modelo de empaquetado antes de prometer el historial en la versión portable. Si se deniega, dejar acceso a Windows. |

No se propone reemplazar Explorer, la pantalla de bloqueo, las solicitudes de elevación ni la seguridad del sistema. Las referencias sirven para estudiar comportamiento y composición; no se incluyeron sus recursos en el ejecutable.
