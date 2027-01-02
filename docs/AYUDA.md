# Ayuda de VEIL

## No veo Expulsar USB o Procesos

Hacé clic derecho en un hueco de la barra y elegí **Editar barra**. Arrastrá los módulos disponibles hacia la barra y guardá. Si hay poco espacio, también podés buscarlos por nombre.

## Un pendrive dice que está en uso

Algún programa tiene abierto un archivo de ahí, y sacarlo así puede arruinarlo. VEIL muestra cuál cuando Windows lo dice. Guardá, cerralo y tocá **Reintentar**. Si no aparece ningún nombre, cerrá también las ventanas del Explorador que estén en ese dispositivo y esperá unos segundos: a veces es el antivirus, que lo está revisando.

Si no aparece en la lista, es que Windows no lo considera un disco para sacar. Los teléfonos, teclados y ratones no están: se desconectan sin más.

## ¿Cómo silencio desde la barra?

Clic derecho en el volumen → **Silencio**. Si querés que un clic silencie, como antes, abrí **Personalización → Barra**, tocá el botón de los clics en la fila de **Sonido** y elegí **Silenciar o activar sonido** en **Clic izquierdo**.

## ¿Cómo cierro una aplicación desde Procesos?

Abrí **Procesos**, hacé clic derecho en su icono y elegí **Salir** si aparece. Windows solo muestra aquí los iconos ocultos. Si falta una aplicación, hacé clic derecho en **Procesos** para acceder al Administrador de tareas.

## Un fondo HTML se ve roto o no responde

Abrí **Fondos → Escenas** y elegí el fondo. Si en su ficha aparece **Lo que le falta**, la página pide archivos que no tiene. Los de internet no llegan nunca, porque las escenas no tienen red: bajalos, guardalos en la carpeta de la escena y cambiá en la página la dirección por el nombre del archivo.

Si no sigue al ratón o no toma los clics, mirá **Interactivo**, ahí mismo. Los clics llegan solo desde el escritorio vacío. Con las animaciones apagadas se muestra una foto quieta.

## No se reproducen los videos de fondo

Abrí **Fondos → Videos**. Si dice «En pausa», ahí mismo está el motivo: una ventana que lo tapa, la batería, una sesión remota. Si un archivo aparece en «No se pudieron ver», también dice por qué. Cuando falta un códec, instalá desde Microsoft Store el que indica (HEVC, AV1 o VP9) o convertí el archivo a H.264. VEIL debe quedar abierto.

## Sigo viendo la barra de Windows

Clic derecho en el logo → **Barra → Ocultar barra Windows**. VEIL no la oculta hasta que se lo pedís.

Si ya lo pediste y sigue ahí, abrí **Personalización → Avanzado**: dice por qué no se pudo, y **Volver a probar** lo intenta de nuevo. VEIL insiste solo varias veces y tu elección no se pierde.

## Queda un espacio debajo del dock

Es la separación del dock. En **Personalización → Dock → Contra el borde** elegí **Pegado**. Si el espacio mide lo mismo que la barra de Windows, copiá el diagnóstico de **Avanzado** y [abrí un aviso](https://github.com/danro-dev/veil/issues).

## VEIL no se abre al prender la computadora

Encendé **Personalización → Avanzado → Abrir VEIL con Windows**. VEIL se abre apenas entrás, con una tarea de Windows que es solo de tu usuario. No figura en la solapa de inicio del Administrador de tareas: se apaga desde el mismo interruptor.

## Quiero volver a la barra de Windows

VEIL no toca tu barra de Windows hasta que elijas ocultarla. Para recuperarla, cualquiera de estas:

1. **Ctrl + Alt + Mayús + T**. Funciona aunque VEIL no responda. Si otro programa ya usa ese atajo, es **Ctrl + Alt + Mayús + B**; Avanzado dice cuál te tocó.
2. Clic derecho en el logo → **Barra → Volver a mostrarla**.
3. Doble clic en `Restaurar barra.cmd`, en la carpeta del programa.
4. Salir de VEIL: la barra vuelve sola.

Si VEIL se cierra por un error, un segundo proceso devuelve la barra enseguida. Si se cierran los dos a la vez, vuelve al abrir VEIL o con `Restaurar barra.cmd`.

Si la barra se oculta sola y no lo querés: Configuración de Windows → Personalización → Barra de tareas → Comportamientos → **Ocultar automáticamente la barra de tareas**.

## Dónde están mis datos

| Copia | Programa | Ajustes y datos |
|---|---|---|
| Instalada | `%LOCALAPPDATA%\Programs\VEIL` | `%LOCALAPPDATA%\VEIL` |
| Portable | La carpeta donde la descomprimiste | La misma carpeta |

Pegá esa ruta en el Explorador para abrirla.

| Archivo o carpeta | Qué guarda |
|---|---|
| `config.toml` | Todos tus ajustes |
| `copias` | Versiones anteriores de tus ajustes |
| `temas`, `perfiles`, `escenas`, `iconos` | Lo que creaste o agregaste |
| `notas` | Notas y tareas de los widgets, en texto común |
| `uso.toml` | Qué aplicaciones abrís más, para ordenar el buscador |
| `charlas` | Tus conversaciones con el asistente, cifradas, si elegiste guardarlas |
| `voz` | El reconocedor de voz y las voces naturales, si los descargaste |
| `cache` | Miniaturas y listas que se pueden volver a hacer |
| `veil.log` | Fallos, si los hubo |

VEIL no tiene cuenta ni envía estadísticas. De fábrica se conecta para una sola cosa: preguntarle a GitHub, una vez por día, si salió otra versión. No manda nada tuyo y se apaga en **Personalización → Avanzado**. El clima, los calendarios suscritos, el asistente y las automatizaciones se conectan solo si los encendés. El reconocedor de voz y las voces naturales se descargan una vez, si los pedís, y después funcionan sin conexión. En **Personalización → Privacidad** ves cada cosa que lee, la apagás o borrás lo guardado.

## Algo falla

- **Quiero otro idioma.** **Personalización → Inicio → Language · Idioma**: English o Español. Cambia en el momento.
- **No abre.** Abrilo de nuevo desde el menú Inicio. Al segundo fallo en un minuto entra en modo seguro, con los ajustes de fábrica y sin tocar los tuyos. Al tercero deja de intentarlo.
- **Un cambio quedó mal.** `Ctrl + Z` en Personalización. Si el archivo de ajustes se dañó, el logo muestra **!**: pulsalo para recuperar la última copia válida.
- **No encuentro la ventana de Personalización.** Tocá **VEIL** en el dock o el engranaje de la barra: vuelve aunque esté minimizada. Si la dejaste en una pantalla que ya no está conectada, aparece en otra.
- **El logo muestra ! después de actualizar Windows.** Una parte de Windows cambió y VEIL dejó de usarla. En **Personalización → Avanzado** dice cuál es y qué usa en su lugar.
- **El dock no se ve.** Con **Ocultar si lo tapan** se aparta cuando una ventana ocupa su lugar: llevá el puntero al borde inferior y dejalo un instante. Volver a abrir VEIL también lo muestra unos segundos.
- **Abrí una versión nueva.** Reemplaza a la que estaba abierta. En **Acerca de VEIL** ves cuál tenés.
- **Un atajo de Windows tarda en abrirse.** Si otra aplicación mantiene apretado Alt, Ctrl, Mayús o Windows, como hacen algunos programas de dictado, VEIL espera a que la suelte y lo dice.
- **No aparece la música, los avisos o la bandeja.** Revisá su interruptor en **Personalización → Privacidad**. Algunas aplicaciones no publican lo que reproducen.
- **El asistente dice que no puede buscar en internet.** En una cuenta de trabajo, quien la administra puede tenerlo apagado; con una clave, fijate en la página del servicio. Con Ollama u otra dirección busca solo en Wikipedia: no tiene noticias ni precios.
- **El asistente dice que se terminaron los pedidos gratis.** OpenRouter da 50 por día con los modelos gratis. Vuelven al día siguiente. Mientras tanto podés elegir otro servicio en **Personalización → Conexiones**.
- **Una respuesta gratis tarda o falla.** Los modelos gratis se saturan. Pedila de nuevo con las flechas, o tocá el nombre del modelo y elegí otro.
- **Con NVIDIA no puede leer mis notas ni mi calendario.** Es a propósito: esa clave es de prueba y sus condiciones prohíben datos personales.
- **No puedo abrir la página que hizo.** Hace falta WebView2, que Windows 11 ya trae. Si falta, VEIL lo dice.
- **No quiero la mascota.** En **Personalización → Conexiones → Quién te atiende** elegí el logo o un icono.
- **El asistente no me oye.** Revisá que Windows deje usar el micrófono: **Configuración → Privacidad y seguridad → Micrófono**, con las aplicaciones de escritorio permitidas. VEIL usa el micrófono predeterminado, que se elige en **Salida y micrófono**.
- **Quiero contarle a alguien qué pasó.** **Avanzado → Diagnóstico** muestra el texto antes de copiarlo. Nada se envía solo.
- **Quiero empezar de cero.** Salí de VEIL y cambiale el nombre a `config.toml`. Al abrir vuelve la bienvenida.

## Usarlo con teclado o con lector de pantalla

- **Ctrl + Alt + F6** entra en la barra. Otra vez, o Tab, pasa al dock. Flechas para moverte, Enter para usar, la tecla Menú para sus opciones y Esc para volver a tu ventana.
- **Ctrl + Alt + O** abre el buscador. Escribí y elegí con las flechas.
- **Tab** recorre los controles de un panel. Un deslizador se cambia con sus botones − y +, o escribiendo el número.
- **Ctrl + Alt + /** muestra todos los atajos. Podés cambiarlos en **Personalización → Atajos**.
- El tamaño del texto está en **Personalización → Apariencia**. VEIL respeta el contraste alto, los efectos de animación y la transparencia de Windows.

## Actualizar y quitar

- **Actualizar:** VEIL lo hace solo. Una vez por día busca la versión nueva, la baja y la instala cuando no usás el equipo: se cierra y vuelve en unos segundos, con tus ajustes. Espera si hay un temporizador, una charla con el asistente o algo a medio editar. Para hacerlo en el momento, **Personalización → Avanzado → Versión nueva**; el interruptor de al lado lo apaga. Con una conexión de uso medido no baja nada si no se lo pedís.
- **Si la versión nueva no abre,** VEIL vuelve solo a la que tenías, te dice por qué en **Avanzado** y no la vuelve a instalar por su cuenta.
- **Actualizar a mano:** abrí el instalador nuevo encima. En la portable, reemplazá `veil.exe` y `veil-scene.exe` con VEIL cerrado. Hace falta una vez si tenés la 1.3.0 o una anterior, que no se actualizan solas.
- **Quitar:** Configuración de Windows → Aplicaciones → Aplicaciones instaladas → VEIL. Primero vuelve la barra de Windows. Tus ajustes se conservan si no decís lo contrario. La portable se quita borrando su carpeta después de salir de VEIL.

VEIL no está firmado. Si lo descargaste, Windows puede avisar que no reconoce el programa: comprobá que el archivo coincida con `SHA256.txt`.
