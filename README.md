# VEIL 1.0 · Windows 11

Un dock, una barra y un escritorio a tu gusto, sin reemplazar Windows. Hecho en Rust, sin cuenta, sin Internet y sin permisos de administrador.

![Escritorio con reloj, calendario, tareas y música, la barra arriba y el dock abajo](docs/capturas/escritorio.png)

| | |
|---|---|
| ![Buscador](docs/capturas/buscador.png) Buscador: aplicaciones, ventanas, archivos, cuentas y ajustes | ![Música](docs/capturas/musica.png) Música, con el volumen de cada aplicación |
| ![Personalización](docs/capturas/personalizacion.png) Personalización: ocho temas y todas las medidas | ![Tema claro](docs/capturas/claro.png) Tema claro y controles |
| ![Vista de reposo](docs/capturas/reposo.png) Vista de reposo | |

Inspirado en [illogical-impulse, de end-4](https://ii.clsty.link/en/general/showcase/), en Hyprland y en la ampliación de los docks de macOS.

## Instalar

Hace falta Windows 11 de 64 bits.

| | Instalada | Portable |
|---|---|---|
| Archivo | `VEIL-1.0.0.exe` | `VEIL-1.0.0-portable.zip` |
| Cómo | Abrilo y elegí **Instalar** | Descomprimila donde quieras y abrí `veil.exe` |
| Programa | `%LOCALAPPDATA%\Programs\VEIL` | Esa carpeta |
| Ajustes y datos | `%LOCALAPPDATA%\VEIL` | La misma carpeta |
| Actualizar | Abrí el instalador nuevo encima | Reemplazá `veil.exe` y `veil-scene.exe` con VEIL cerrado |
| Quitar | Configuración de Windows → Aplicaciones | Salí de VEIL y borrá la carpeta |

La primera vez, una bienvenida de cuatro pasos te deja elegir estilo y aplicaciones. **Tu barra de Windows queda como está** hasta que elijas ocultarla, y VEIL no se abre con Windows si no lo pedís. Al quitarlo vuelve tu barra y tus ajustes se conservan, salvo que digas lo contrario.

VEIL no está firmado: Windows puede avisar que no reconoce el programa. Comprobá que el archivo coincida con `SHA256.txt`.

**[Ayuda](docs/AYUDA.md)**: cómo volver a la barra de Windows, dónde están tus datos y qué hacer si algo falla.

## Uso

**Ctrl + Alt + O** abre la vista general en el monitor de la ventana activa, incluso con el dock oculto. Escribí directamente para combinar ventanas, aplicaciones y acciones. «Cambiar a» enfoca una ventana existente y «Abrir» inicia el acceso directo.

**Ctrl + Alt + F6** entra con el teclado en la barra y, otra vez, en el dock. Flechas para moverte, Enter para usar, la tecla Menú para las opciones y Esc para volver. La barra, el dock, los menús, los paneles y los widgets dicen su nombre y su estado a Narrador.

**Música** aparece en la barra cuando una aplicación publica una reproducción en Windows. Pulsá la portada para ver los controles disponibles y los tiempos para saltar diez segundos. La rueda sobre la canción ajusta el volumen de esa aplicación. Elegí Automático, Siempre o Nunca en la flor → Música. En automático se ocultan los videos que ya estaban pausados al abrir VEIL.

| Gesto | Resultado |
|---|---|
| Clic en la flor / clic derecho | Lanzador / menú con Personalización, búsqueda, tareas de Windows, energía y salida |
| Clic derecho en los extremos o el separador del dock | Menú del dock, con tamaño de iconos |
| Clic derecho en un hueco de la barra | Menú de la barra: alto, forma, módulos y Editar barra |
| Ctrl+rueda sobre el dock / Mayús+rueda | Tamaño de los iconos / subir o bajar el dock |
| Ctrl+rueda sobre la barra superior / Mayús+rueda | Alto de la barra / tamaño de sus iconos |
| Clic en Buscar | Vista general |
| Clic en el reloj / clic derecho | Calendario / segundos, formato, fecha, segunda zona, temporizador y mantener despierto |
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

El **clic en la flor** abre el lanzador con todas las aplicaciones instaladas, las fijadas y las que más usás. Escribí en cualquier momento para buscar; al borrar volvés a la misma ficha. Soltá una aplicación sobre otra para hacer una carpeta, o en el dock para fijarla. `Alt` con una letra salta a ella. Si preferís que la flor abra la vista general o Personalización, cambialo en **Personalización → Buscador**, junto con el estilo, las columnas y el tamaño.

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

Para grabar una combinación, abrí la flor → Atajos y pulsá Grabar. Usá Ctrl o Alt con una letra, número, F1–F24, una flecha o un signo. Mayús es opcional. Esc cancela. Ctrl+Alt+/ muestra las combinaciones vigentes. La tabla [hotkeys] admite identificadores del catálogo y conserva la combinación anterior si Windows rechaza el cambio.

Los ajustes se guardan en `config.toml`, con copias en la carpeta `copias`. Si el archivo se daña, abrí Personalización para revisar el error o recuperar la última copia válida. En Avanzado podés revisar el diagnóstico antes de copiarlo. El modo seguro se activa al segundo fallo en un minuto y el tercero detiene el reinicio automático.

Para medir durante un minuto usá el argumento --medir 60 --aislado target/prueba. El informe medicion.toml contiene CPU, memoria privada, recursos gráficos y tiempos de dibujo. Los percentiles se incluyen solo si hubo muestras. Mientras mide, los widgets se dibujan aunque los tape una ventana, para contar el peor caso.

## Personalización

**Flor → clic derecho → Personalización**, o el engranaje de la barra, abre trece secciones y un buscador. Escribí «cristal», «bordes» o «reloj» y Enter te lleva al ajuste. Los deslizadores muestran el cambio mientras los arrastrás y guardan al soltar; **Esc** cancela. Los botones − y + dan pasos exactos y la rueda también funciona sobre cada deslizador.

Un punto marca lo que cambiaste; pulsalo para volver al valor de fábrica. **Ctrl+Z** deshace y **Ctrl+Y** rehace los últimos 20 cambios.

- **Inicio**: perfiles y lo que está en uso. **Impulso**, **Cristal**, **Concentración** y **Táctil** cambian todo de una vez sin tocar anclados ni atajos. Podés guardar el tuyo con nombre y cambiarlo desde el clic derecho de la flor.
- **Apariencia**: ocho temas para mirar con el puntero y elegir con un clic, claro u oscuro a mano, como Windows o por horario, colores sacados del fondo, bordes, sombra, letra y tamaño del texto. **Exportar tema** crea un archivo `.veiltema` para compartir; al importar uno ves el antes y el después.
- **Dock**: tamaños rápidos, medidas que se mueven juntas, borde de la pantalla, alineación, reserva de lugar y el icono y nombre de cada aplicación. Pulsá el número de una medida para escribirlo. Con distancia 0 el dock toca el borde.
- **Barra**: forma **Curva**, **Flotante** o **Recta**, alto, tamaño de iconos, curva y módulos. La curva abraza las esquinas de la pantalla y deja pasar los clics a la ventana que tiene debajo.
- **Menús**: densidad, iconos, atajos, espera del submenú y el contenido de cada uno. Pulsá una fila para ocultarla, arrastrala para moverla o agregá un programa propio.
- **Escritorio**: widgets y vista de reposo.
- **Controles**: mosaicos, indicador de volumen y brillo, espacios de trabajo, avisos, esquinas activas, juegos y reglas.
- **Privacidad**: qué lee VEIL, un interruptor para cada cosa, **Apagar todo** y **Borrar datos**. Lo guardado queda en tu carpeta y nada sale del equipo.
- **Música**, **Buscador**, **Atajos** y **Pantallas** reúnen el resto. En **Avanzado** están abrir VEIL con Windows, la bienvenida, el diagnóstico y **Acerca de VEIL**.

**Editar barra** permite arrastrar los módulos entre izquierda, centro y derecha. Los que sueltes afuera quedan disponibles, junto a segunda hora, CPU y memoria, separador, espacio y texto fijo. Con teclado: flechas para elegir, Alt y flechas para mover, Supr para quitar y Enter para guardar.

**Desenfocar el fondo** difumina en vivo lo que hay detrás del dock, la barra y los paneles. **Tinte del cristal** decide cuánto color lleva encima: menos tinte deja ver más y resta contraste al texto. Si Windows tiene apagados los **Efectos de transparencia**, ahorra batería o usa contraste alto, los fondos son opacos y en Dock aparece **Opacidad** en su lugar.

**Medidas originales** restablece los tamaños sin tocar colores ni anclados. Las animaciones se apagan desde Apariencia y también cuando Windows tiene desactivados los efectos de animación.

## Fondos y escenas

**Personalización → Apariencia → Fondos**, el icono de imagen de los paneles, o «fondos» en el buscador.

- **Imágenes.** Agregá tus carpetas: VEIL solo las lee. Al tocar una imagen, el dock y los paneles toman sus colores para que veas cómo queda; el escritorio cambia recién con **Aplicar**. Podés elegir la pantalla, el ajuste, desenfocarla u oscurecerla.
- **Presentación.** Una carpeta que rota cada tantos minutos, o hasta cuatro imágenes según la hora.
- **Volver al que tenía** recupera el fondo anterior al primer cambio.
- **Escenas.** Fondos animados que reaccionan al puntero, a la música o al tema: Aurora, Constelación, Lluvia en la ventana, Reloj, Vinilo, Ondas, Profundidad y Video. Cada una muestra qué recibe y cuánto consume. **En una ventana** la muestra sin tocar el escritorio. La primera vez que encendés una, se prueba 15 segundos detrás de los iconos y se quita sola si no confirmás.

Las escenas se detienen cuando una ventana las tapa y se cierran con juegos, la sesión bloqueada o al ahorrar energía. No tienen red ni reciben el teclado. Si ya usás LiveWall u otro programa de fondos animados, cerralo antes. [Cómo hacer la tuya](docs/ESCENAS.md).

## Widgets y vista de reposo

**Personalización → Escritorio → Editar escritorio**, o «editar escritorio» en el buscador. Arrastrá desde la bandeja lo que quieras: reloj, calendario, música, sistema, batería, notas, tareas, accesos, fotos, cuenta atrás o una escena. Movelos con el ratón o las flechas y cambiá el tamaño desde la esquina. Clic derecho en uno para sus opciones.

Los widgets quedan debajo de tus ventanas y siguen a la vista con `Win + D`. Las notas y las tareas son archivos de texto en la carpeta `notas`: quitar el widget no las borra.

**Vista de reposo**: la hora, la música y lo que elijas, a pantalla completa. Abrila desde el clic derecho en la flor o hacé que entre sola después de unos minutos sin uso; de fábrica no entra sola. Se cierra con una tecla, un clic o al mover el ratón. No protege tu sesión: si querés que al volver Windows pida la contraseña, dejá **Bloqueo** en «Al volver». También puede ser tu protector de pantalla: VEIL prepara el archivo y lo elegís vos en el panel de Windows.

## Controles, espacios y reglas

Clic derecho en el sonido de la barra → **Controles**, o buscá «controles»: Wi-Fi, Bluetooth, modo oscuro, volumen y brillo de verdad. El cuerpo de cada mosaico cambia el estado y la flecha abre el detalle. Los que llevan **↗** abren Windows, porque no hay otra forma admitida de cambiarlos. **Mezclador** muestra el volumen de cada aplicación.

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

La barra superior va de borde a borde. Mide 22 unidades de alto, que se multiplican por la escala del monitor: 28 píxeles al 125 %. Dejá **Reservar espacio** encendido para que las aplicaciones maximizadas queden debajo. Con **Flor → Dock → Ocultar si lo tapan**, el dock se aparta solo cuando una ventana ocupa su sitio, esté maximizada o no, y vuelve al quedar libre. Para verlo antes, llevá el puntero al borde inferior y dejalo ahí un instante.

- **Centro**: cada icono corresponde a una ventana. Dejá el puntero encima para ver su título. Clic para activarla. Clic derecho para ver todas. El reloj abre el calendario.
- **Derecha**: red abre el panel Wi-Fi de VEIL. Para redes guardadas se puede solicitar conexión mediante Windows. Las nuevas usan Configuración. Windows puede exigir permiso de ubicación para listar redes. Rueda sobre sonido para cambiar volumen, clic para silenciar y clic derecho para controles. El engranaje abre Ajustes; clic derecho muestra el escritorio.
- **Flor → Barra → Ocultar barra Windows** (`replace_taskbar`, apagado en la plantilla portable): mientras VEIL está abierto, un segundo proceso del mismo ejecutable guarda el estado anterior en `veil.taskbar.state`, solicita autoocultamiento y oculta las barras de tareas. Explorer sigue funcionando. La opción también afecta a pantallas secundarias.
- **Recuperación**: `Ctrl + Alt + Mayús + T`, **Flor → Barra → Volver a mostrarla** o `Restaurar barra.cmd`. Si ambos procesos terminaron, ejecutá el archivo desde la misma carpeta antes de borrar el estado. Con VEIL activo, la recuperación desactiva la preferencia. Al salir normalmente se restaura la barra y se conserva la preferencia para el siguiente inicio.
- **Bandeja** depende de los controles que expone Explorer. Si están ocultos, el panel ofrece accesos locales y una opción para recuperar los iconos de terceros. [Cobertura y límites](docs/BARRA-WINDOWS.md).
- Buscá «reservar», «agrupar», «alineación», «segundos», «táctil» o «pantallas» en la vista general para cambiar esos ajustes. Las opciones de reserva y múltiples pantallas son experimentales y se inician apagadas.

En el primer inicio se crea `config.toml` con la plantilla incorporada de `config.example.toml`. Los cambios del panel se guardan en `config.toml` y reemplazan sus comentarios. Es un archivo local excluido de Git: puede contener rutas personales. La barra superior es opcional.

## Compilación

Para probar sin afectar la copia abierta, ejecutá `.\build.cmd run --locked -- --aislado target\prueba`. La carpeta de prueba tiene configuración propia y las ventanas llevan el sufijo «· prueba». Se desactivan el atajo global, la reserva de espacio y la gestión de la barra de Windows.

Rust estable x64 MSVC, Visual Studio Build Tools con C++ y Windows SDK. En una consola de desarrollo:

```powershell
.\build.cmd build --release --locked
.\build.cmd test --locked
.\build.cmd clippy --locked -- -D warnings
.\build.cmd run --locked -- --preview
.\build.cmd run --locked -- --check-overview
.\build.cmd run --locked -- --check-controls --aislado target\prueba
.\build.cmd run --locked -- --check-walls --aislado target\prueba
.\build.cmd run --locked -- --check-desk --aislado target\prueba
.\build.cmd run --locked -- --check-control --aislado target\prueba
.\build.cmd run --locked -- --check-final --aislado target\prueba
.\build.cmd run --locked -- --check-aguante --aislado target\prueba
.\build.cmd test --locked --test escena -- --ignored
.\build.cmd test --locked --test aguante -- --ignored
```

`empaquetar.cmd` deja en `target\entrega` el instalador, la versión portable y `SHA256.txt`. Para ver qué haría el instalador sin instalar nada: `VEIL-1.0.0.exe --simular --carpeta <ruta>`. Si cambian las bibliotecas, `python docs\plan\recetas\licencias.py` rehace la lista de licencias.

Si están instaladas las herramientas MSVC pero faltan las bibliotecas del SDK, esta copia admite las del paquete oficial [Microsoft.Windows.SDK.CPP.x64](https://www.nuget.org/packages/Microsoft.Windows.SDK.CPP.x64/10.0.26100.9457) extraído bajo `target\sdk`. Esa carpeta es local y `cargo clean` la borra. Para recompilar el ejecutable de producción, primero cerrar VEIL desde la flor.

`--preview` genera archivos `*.preview.png` de las superficies sin mostrarlas. La vista general usa títulos genéricos y la bandeja se dibuja sin nombres reales. También mide cuánto tarda cada cuadro. Las capturas incluyen iconos y métricas locales y están excluidas de Git. Las de este archivo se rehacen con `--preview --aislado <carpeta> --capturas`: el fondo, la portada y las notas son inventados. `--check-overview` es una prueba de desarrollo con VEIL cerrado: abre brevemente la vista, comprueba búsqueda y paneles y cierra sin enviar teclas a otras aplicaciones. Queda la prueba con el atajo físico. `--check-controls` recorre menús, barra, Personalización y Editar barra con un puntero ficticio, sin mover el ratón, y guarda solo en la carpeta aislada. `--check-walls` recorre Fondos y abre una escena fuera de la pantalla, sin cambiar el fondo. `--check-desk` usa los once widgets, el modo edición y la vista de reposo, que dibuja fuera de la pantalla y no bloquea. `--check-control` vuelve a poner el volumen y el brillo que lee, cuenta los avisos sin tocarlos, mueve tres ventanas propias y comprueba que en modo tranquilo haya cero repintados. `--check-final` lee la barra, el dock, los paneles y los widgets como un lector de pantalla, los recorre con el teclado y comprueba que con todo apagado en Privacidad no se lea nada. `--check-aguante` comprime un uso largo en un minuto: cientos de aperturas, suspensiones y pantallas nuevas, y falla si la memoria, los objetos o las ventanas crecen; con `--vueltas 400` dura unos diez minutos. Solo corre una copia aislada a la vez: ejecutalas de a una. La prueba `escena` abre una escena hostil y verifica que no pueda salir. `aguante` cierra a la fuerza VEIL y su auxiliar con una barra ficticia y verifica que siempre vuelva.

[Ayuda](docs/AYUDA.md) · [Especificación actual](docs/SPEC.md) · [Hacer una escena](docs/ESCENAS.md) · [Arquitectura](docs/ARCHITECTURE.md) · [Referencias visuales](docs/REFERENCIAS.md) · [72 tareas y pruebas](docs/BACKLOG.md) · [Roadmap](docs/ROADMAP.md)
