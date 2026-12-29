<div align="center">

<img src="docs/capturas/icono.png" alt="La flor de VEIL" width="96" height="96">

# VEIL

**Tu escritorio de Windows 11, a tu manera.**<br>
Dock, barra, lanzador, widgets y fondos animados en un solo programa. Sin reemplazar Windows.

![Versión 1.0.0](https://img.shields.io/badge/versión-1.0.0-f4b6a6?labelColor=232326)
![Windows 11 de 64 bits](https://img.shields.io/badge/Windows_11-x64-3d3d44?labelColor=232326)
![Hecho en Rust](https://img.shields.io/badge/Rust-Win32_nativo-3d3d44?labelColor=232326&logo=rust&logoColor=white)
![Sin telemetría](https://img.shields.io/badge/telemetría-ninguna-3d3d44?labelColor=232326)
[![Licencia MIT](https://img.shields.io/badge/licencia-MIT-3d3d44?labelColor=232326)](LICENSE)

[Qué trae](#qué-trae) · [Instalar](#instalar) · [Primeros pasos](#primeros-pasos) · [Privacidad](#privacidad) · [Cómo funciona](#cómo-funciona) · [Guía completa](docs/GUIA.md)

</div>

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/capturas/claro.png">
  <img alt="Un escritorio con VEIL: la barra arriba, widgets de reloj, tareas, calendario y música, y el dock abajo con un icono ampliado" src="docs/capturas/escritorio.png" width="100%">
</picture>

<table>
  <tr>
    <td width="33%" valign="top">
      <b>Todo en uno</b><br>
      Dock con ampliación, barra por módulos, buscador, widgets, fondos y centro de controles que comparten tema, atajos y ajustes.
    </td>
    <td width="33%" valign="top">
      <b>Liviano de verdad</b><br>
      Un ejecutable de 8 MB, sin Electron. En reposo usa menos del 0,1 % del procesador, y con juegos deja de dibujar.
    </td>
    <td width="33%" valign="top">
      <b>Nada irreversible</b><br>
      Tu barra de Windows queda como está hasta que elijas ocultarla. Si VEIL se cierra, un segundo proceso la devuelve.
    </td>
  </tr>
</table>

## Qué trae

| | |
|---|---|
| **Dock** | En los cuatro bordes, con miniaturas en vivo, carpetas, Papelera y avisos por aplicación. Se aparta solo si una ventana lo tapa. |
| **Barra** | 18 módulos para ordenar arrastrando: música, ventanas, reloj, red, sonido, batería, bandeja y más. Curva, flotante o recta. |
| **Buscador** | Aplicaciones, ventanas, archivos, acciones, emojis, cuentas y conversiones. Entiende errores de tipeo y aprende de lo que más abrís. |
| **Aspecto** | Ocho temas, cuatro perfiles, cristal, bordes, sombras y todas las medidas. Los temas se exportan en un archivo para compartir. |
| **Fondos** | Imagen por pantalla, presentación, cambio según la hora y ocho escenas animadas. Podés [hacer la tuya](docs/ESCENAS.md) en HTML. |
| **Widgets** | Once: reloj, calendario, música, sistema, batería, notas, tareas, accesos, fotos, cuenta atrás y escena. |
| **Controles** | Wi-Fi, Bluetooth, volumen por aplicación y brillo por pantalla, con el estado real de Windows. |
| **Automatismos** | Espacios de trabajo que reabren y ubican tus ventanas, reglas, temporizador, esquinas activas y vista de reposo. |

<table>
  <tr>
    <td width="50%"><a href="docs/capturas/buscador.png"><img alt="El buscador con resultados de aplicaciones, ventanas y archivos" src="docs/capturas/buscador-detalle.jpg"></a><br><sub><b>Buscador.</b> Un solo lugar para abrir, calcular y encontrar</sub></td>
    <td width="50%"><a href="docs/capturas/musica.png"><img alt="El panel de música con portada, avance y volumen" src="docs/capturas/musica-detalle.jpg"></a><br><sub><b>Música.</b> Lo que suena, con el volumen de cada aplicación</sub></td>
  </tr>
  <tr>
    <td width="50%"><a href="docs/capturas/personalizacion.png"><img alt="La galería de temas en Personalización" src="docs/capturas/personalizacion-detalle.jpg"></a><br><sub><b>Personalización.</b> Pasá el puntero por un tema y mirá cómo queda</sub></td>
    <td width="50%"><a href="docs/capturas/reposo.png"><img alt="La vista de reposo con la hora sobre un paisaje" src="docs/capturas/reposo-detalle.jpg"></a><br><sub><b>Vista de reposo.</b> Tu hora, tu música y tu fondo</sub></td>
  </tr>
</table>

## Instalar

Todavía no hay una descarga publicada. Se compila en tu equipo con [Rust y las herramientas de C++ de Visual Studio](docs/desarrollo/COMPILAR.md):

```powershell
git clone https://github.com/danro-dev/veil.git
cd veil
.\empaquetar.cmd
```

En `target\entrega` quedan las dos versiones:

| | Instalada | Portable |
|---|---|---|
| Archivo | `VEIL-1.0.0.exe` | `VEIL-1.0.0-portable.zip` |
| Cómo se usa | Abrilo y elegí **Instalar** | Descomprimila y abrí `veil.exe` |
| Tus datos | `%LOCALAPPDATA%\VEIL` | La misma carpeta del programa |
| Quitar | Configuración → Aplicaciones | Salí de VEIL y borrá la carpeta |

No pide permisos de administrador ni se abre con Windows si no lo aceptás. El programa no está firmado, así que Windows puede avisar que no lo reconoce.

## Primeros pasos

La primera vez, una bienvenida de cuatro pasos te deja elegir estilo, aplicaciones y qué hacer con la barra de Windows. Después, con esto alcanza:

| Atajo o gesto | Qué hace |
|---|---|
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>O</kbd> | Vista general y buscador |
| Clic en la flor | Lanzador con todas tus aplicaciones |
| Clic derecho en la flor | Personalización, energía y salida |
| <kbd>Ctrl</kbd> + rueda sobre el dock o la barra | Cambia el tamaño |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>F6</kbd> | Entra en la barra con el teclado; otra vez, en el dock |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>/</kbd> | Muestra todos los atajos |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Mayús</kbd> + <kbd>T</kbd> | **Devuelve la barra de Windows**, aunque VEIL no responda |

En el buscador, el primer signo cambia lo que hace: `=` calcula, `>` acciones, `/` archivos, `@` ventanas, `:` emojis y `?` la web.

El resto está en la **[guía completa](docs/GUIA.md)**, y si algo falla, en la **[ayuda](docs/AYUDA.md)**.

## Privacidad

**Nada sale de tu equipo.** VEIL no tiene cuenta, no mide cómo lo usás y no se conecta a Internet. Una búsqueda web se abre en tu navegador, y solo cuando la confirmás.

- **Personalización → Privacidad** muestra las ocho cosas que VEIL puede leer, dónde queda cada una y un interruptor para apagarla.
- El portapapeles y los avisos vienen apagados. Ninguno de los dos se guarda en disco.
- **Borrar datos** elimina historial, notas y registros, y conserva tus temas y ajustes.
- Las escenas corren en un proceso aparte, sin red ni teclado.

## Cómo funciona

```mermaid
flowchart TB
    V["<b>veil.exe</b><br>dock, barra, paneles y widgets"]
    G["<b>veil.exe</b>, auxiliar<br>cuida la barra de Windows"]
    S["<b>veil-scene.exe</b>, opcional<br>fondos en HTML, sin red"]
    V <-->|"si uno se cierra, el otro<br>devuelve la barra"| G
    V -->|"abre, detiene<br>y cierra"| S
```

Explorer sigue funcionando debajo. VEIL dibuja sus ventanas con Win32 y GDI+, y pide a Windows el desenfoque, las miniaturas, el sonido y la música. Solo `veil-scene.exe` carga WebView2, y nada más que mientras hay una escena.

Cuatro funciones usan partes de Windows sin contrato público: ocultar su barra, leer la bandeja, leer los anclados y poner escenas detrás de los iconos. VEIL las comprueba al iniciar. Si una actualización las cambia, usa una alternativa y te lo explica.

| Medido en Windows 11, con 12 procesadores y una pantalla al 125 % | |
|---|---|
| Procesador en reposo, sin widgets | 0,065 % del equipo |
| Procesador con Sistema y Música en el escritorio | 0,090 % del equipo |
| Barra de Windows de vuelta al cerrar VEIL a la fuerza | 256 ms como mucho |
| Memoria tras abrir y cerrar 5600 superficies | de 52,7 a 55,1 MB |

La barra se midió con una ficticia, y la memoria, en una compilación de desarrollo. [El detalle está en Arquitectura](docs/desarrollo/ARCHITECTURE.md).

## Estado

La 1.0 tiene todo lo planeado y pasa 245 pruebas automáticas. Es una versión nueva y se probó en un solo equipo. **Falta comprobar** la instalación en una cuenta limpia, dos monitores con escalas distintas, un recorrido completo con Narrador y juegos en pantalla completa exclusiva. [La lista entera](docs/desarrollo/ROADMAP.md).

La interfaz está en español. ¿Encontraste un fallo? [Abrí un aviso](https://github.com/danro-dev/veil/issues) con el texto de **Personalización → Avanzado → Diagnóstico**: no incluye títulos de ventanas ni rutas.

## El repositorio

```text
src/                 el programa, en Rust
  bin/veil-scene/    proceso de los fondos en HTML
  bin/veil-instalar  instalador
assets/              icono, temas, perfiles y escenas de fábrica
tests/               escena hostil y recuperación de la barra
docs/                guía, ayuda, escenas y capturas
docs/desarrollo/     contrato de uso, arquitectura, plan y recorrido
```

[Compilar y probar](docs/desarrollo/COMPILAR.md) · [Contrato de uso](docs/desarrollo/SPEC.md) · [Arquitectura](docs/desarrollo/ARCHITECTURE.md) · [Hacer una escena](docs/ESCENAS.md)

## Licencia y créditos

[MIT](LICENSE) · desarrollado por [danrodev](https://github.com/danro-dev). Las bibliotecas incluidas conservan [sus licencias](docs/LICENCIAS.txt).

Inspirado en [illogical-impulse, de end-4](https://github.com/end-4/dots-hyprland), en [Hyprland](https://hypr.land) y en el dock de macOS. VEIL es independiente de esos proyectos y de Microsoft.
