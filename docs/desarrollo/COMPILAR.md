# Compilar y probar

## Qué hace falta

- Windows 11 de 64 bits.
- Rust estable, x64 MSVC.
- Visual Studio Build Tools con C++ y el SDK de Windows.

`build.cmd` busca las herramientas y le pasa el resto a `cargo`. Si tenés MSVC pero te faltan las bibliotecas del SDK, extraé el paquete oficial [Microsoft.Windows.SDK.CPP.x64](https://www.nuget.org/packages/Microsoft.Windows.SDK.CPP.x64/10.0.26100.9457) en `target\sdk`. Esa carpeta es local y `cargo clean` la borra.

## Compilar

```powershell
.\build.cmd build --release --locked
.\Veil.cmd
```

`Veil.cmd` abre `target\release\veil.exe` y compila si todavía no existe. Para volver a compilar, primero salí de VEIL desde el logo.

```powershell
.\empaquetar.cmd
```

Deja en `target\entrega` el instalador, la versión portable y `SHA256.txt`. Para ver qué haría el instalador sin instalar nada: `VEIL-1.1.0.exe --simular --carpeta <ruta>`. Si cambian las bibliotecas, `python docs\desarrollo\plan\recetas\licencias.py` rehace la lista de licencias.

## Publicar una versión

1. Subí `version` en `Cargo.toml` y escribí `docs/versiones/<versión>.md`: en inglés y, después de una línea `---`, en español.
2. Con eso ya en `main`, poné la etiqueta. Tiene que coincidir con la versión:

```powershell
git tag v1.1.0
git push origin v1.1.0
```

GitHub corre las pruebas, arma el instalador y la versión portable, los prueba sin instalar y publica la página de la versión. Para ensayar sin publicar nada, abrí **Actions → Release → Run workflow**: los archivos quedan ahí para descargarlos.

## Probar sin tocar tu escritorio

Usá siempre `--aislado <carpeta>`. Esa copia tiene su propia configuración y sus ventanas llevan el sufijo «· prueba». No registra atajos globales, no reserva espacio y no toca la barra de Windows.

```powershell
.\build.cmd run --locked -- --aislado target\prueba
```

### Sin abrir ventanas

```powershell
.\build.cmd test --locked
.\build.cmd clippy --locked --all-targets -- -D warnings
.\build.cmd run --locked -- --preview --aislado target\prueba
```

`--preview` dibuja cada superficie en un `*.preview.png` y mide cuánto tarda cada cuadro. Los archivos incluyen iconos y medidas de tu equipo, así que Git los ignora.

### Rehacer las imágenes

Hacen falta Python con Pillow y Microsoft Edge. El paisaje, la canción y las notas de las capturas son inventados.

```powershell
.\build.cmd run --locked -- --preview --aislado target\en --capturas --idioma en
.\build.cmd run --locked -- --preview --aislado target\en --capturas --promo --pieza charla --idioma en
.\build.cmd run --locked -- --preview --aislado target\en --capturas --movimiento --idioma en
python docs\desarrollo\plan\recetas\portada.py target\en\capturas docs\capturas en
.\build.cmd run --locked -- --preview --aislado target\es --capturas --idioma es
.\build.cmd run --locked -- --preview --aislado target\es --capturas --promo --pieza charla --idioma es
python docs\desarrollo\plan\recetas\portada.py target\es\capturas docs\capturas\es es
```

`python docs\desarrollo\plan\recetas\logo.py` vuelve a escribir el icono y los archivos de `assets\logo`. `instalador.py`, en la misma carpeta, hace lo mismo con el sol y el velo del instalador.

### El instalador

Lleva adentro lo que haya en `target\entrega\partes`, así que primero corré `empaquetar.cmd`. `--fotos` dibuja cada pantalla en los dos idiomas y falla si algo se pisa. `--probar` abre la ventana y la recorre sola, sin instalar:

```powershell
.\build.cmd build --locked --features instalador --bin veil-instalar
target\debug\veil-instalar.exe --fotos target\fotos
python docs\desarrollo\plan\recetas\oculto.py 40 target\debug\veil-instalar.exe --simular --carpeta target\prueba --probar
```

### Con ventanas en pantalla

Abren docks y paneles de verdad mientras duran. Cada carpeta de `--aislado` admite una copia a la vez; con carpetas distintas pueden correr juntas.

| Prueba | Qué comprueba |
|---|---|
| `--check-overview` | Vista general, búsqueda y paneles. Se corre con VEIL cerrado |
| `--check-controls` | Menús, barra, Personalización y Editar barra, con un puntero ficticio |
| `--check-walls` | Fondos y escenas fuera de la pantalla: agregar un HTML, las tres posiciones de «Interactivo» con un puntero inventado y el aviso de lo que falta. Usa las páginas de `tests/escenas/`. No cambia tu fondo |
| `--check-desk` | Los once widgets, el modo edición y la vista de reposo. No bloquea la sesión |
| `--check-control` | Volumen, brillo, avisos, ventanas propias y cero repintados en modo tranquilo |
| `--check-costado` | El asistente al costado: su icono, fijarlo, convivir con otras ventanas, y cambiar el aspecto y deshacerlo con un servicio de mentira |
| `--check-final` | Lector de pantalla, teclado y que con todo apagado en Privacidad no se lea nada |
| `--check-mono` | Clics, teclas y arrastres al azar, sin tocar nada fuera de VEIL. `--semilla` repite un recorrido y `--segundos` lo alarga |
| `--check-aguante` | Uso largo en un minuto. Falla si crecen la memoria, los objetos o las ventanas. Con `--vueltas 400` dura unos diez minutos |

```powershell
.\build.cmd run --locked -- --check-final --aislado target\prueba
```

Para que no aparezcan en tu pantalla, correlas en un escritorio de Windows aparte. Con `--escenas` si la prueba las usa (`--check-walls` y `--check-desk`):

```powershell
python docs\desarrollo\plan\recetas\oculto.py 90 target\debug\veil.exe --check-controls --aislado target\prueba
```

Qué del ratón le llega a una escena detrás de los iconos, entre ventanas y sobre un icono, se prueba contra un escritorio de mentira con las mismas clases que el de Explorer:

```powershell
python docs\desarrollo\plan\recetas\oculto.py 110 --escenas python -u docs\desarrollo\plan\recetas\escritorio_falso.py target\tmp\falso
```

Otras dos pruebas arrancan procesos propios:

```powershell
.\build.cmd test --locked --test escena -- --ignored --test-threads=1
.\build.cmd test --locked --test aguante -- --ignored
```

`escena` abre una página hostil y verifica que no pueda salir de su encierro. `aguante` cierra a la fuerza VEIL y su auxiliar, con una barra ficticia, y verifica que siempre vuelva.

## Para seguir leyendo

[Contrato de uso](SPEC.md) · [Arquitectura](ARCHITECTURE.md) · [Recorrido](ROADMAP.md) · [Tareas](BACKLOG.md) · [Plan de la 0.8 a la 1.0](plan/README.md) · [Barra de Windows](BARRA-WINDOWS.md) · [Referencias](REFERENCIAS.md)
