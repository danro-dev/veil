# Ayuda de VEIL

## No veo Expulsar USB o Procesos

Hacé clic derecho en un hueco de la barra y elegí **Editar barra**. Arrastrá los módulos disponibles hacia la barra y guardá. Si hay poco espacio, también podés buscarlos por nombre. Para retirar un dispositivo esperá la confirmación de Windows.

## ¿Cómo cierro una aplicación desde Procesos?

Abrí **Procesos**, hacé clic derecho en su icono y elegí **Salir** si aparece. Windows solo muestra aquí los iconos ocultos. Si falta una aplicación, hacé clic derecho en **Procesos** para acceder al Administrador de tareas.

## No se reproducen los videos de fondo

Abrí **Fondos → Videos**. Si dice «En pausa», ahí mismo está el motivo: una ventana que lo tapa, la batería, una sesión remota. Si un archivo aparece en «No se pudieron ver», también dice por qué. Cuando falta un códec, instalá desde Microsoft Store el que indica (HEVC, AV1 o VP9) o convertí el archivo a H.264. VEIL debe quedar abierto.

## Quiero volver a la barra de Windows

VEIL no toca tu barra de Windows hasta que elijas ocultarla. Para recuperarla, cualquiera de estas:

1. **Ctrl + Alt + Mayús + T**. Funciona aunque VEIL no responda.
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
| `voz` | El reconocedor de voz, si lo descargaste |
| `cache` | Miniaturas y listas que se pueden volver a hacer |
| `veil.log` | Fallos, si los hubo |

VEIL no tiene cuenta ni envía estadísticas, y de fábrica no se conecta a internet. El clima, los calendarios suscritos, el asistente y las automatizaciones lo hacen solo si los encendés. El reconocedor de voz se descarga una vez, si lo pedís, y después funciona sin conexión. En **Personalización → Privacidad** ves cada cosa que lee, la apagás o borrás lo guardado.

## Algo falla

- **Quiero otro idioma.** **Personalización → Inicio → Language · Idioma**: English o Español. Cambia en el momento.
- **No abre.** Abrilo de nuevo desde el menú Inicio. Al segundo fallo en un minuto entra en modo seguro, con los ajustes de fábrica y sin tocar los tuyos. Al tercero deja de intentarlo.
- **Un cambio quedó mal.** `Ctrl + Z` en Personalización. Si el archivo de ajustes se dañó, el logo muestra **!**: pulsalo para recuperar la última copia válida.
- **El logo muestra ! después de actualizar Windows.** Una parte de Windows cambió y VEIL dejó de usarla. En **Personalización → Avanzado** dice cuál es y qué usa en su lugar.
- **El dock no se ve.** Con **Ocultar si lo tapan** se aparta cuando una ventana ocupa su lugar: llevá el puntero al borde inferior y dejalo un instante. Volver a abrir VEIL también lo muestra unos segundos.
- **Abrí una versión nueva.** Reemplaza a la que estaba abierta. En **Acerca de VEIL** ves cuál tenés.
- **Un atajo de Windows tarda en abrirse.** Si otra aplicación mantiene apretado Alt, Ctrl, Mayús o Windows, como hacen algunos programas de dictado, VEIL espera a que la suelte y lo dice.
- **No aparece la música, los avisos o la bandeja.** Revisá su interruptor en **Personalización → Privacidad**. Algunas aplicaciones no publican lo que reproducen.
- **El asistente dice que no puede buscar en internet.** En una cuenta de trabajo, quien la administra puede tenerlo apagado; con una clave, fijate en la página del servicio. Con Ollama u otra dirección busca solo en Wikipedia: no tiene noticias ni precios.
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

- **Actualizar:** abrí el instalador nuevo encima. Tus ajustes se conservan. En la portable, reemplazá `veil.exe` y `veil-scene.exe` con VEIL cerrado.
- **Quitar:** Configuración de Windows → Aplicaciones → Aplicaciones instaladas → VEIL. Primero vuelve la barra de Windows. Tus ajustes se conservan si no decís lo contrario. La portable se quita borrando su carpeta después de salir de VEIL.

VEIL no está firmado. Si lo descargaste, Windows puede avisar que no reconoce el programa: comprobá que el archivo coincida con `SHA256.txt`.
