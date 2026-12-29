# Entrega 9 · Versión final (1.0)

[Volver al plan](README.md) · Tareas L01 a L06, J06

VEIL sale en **una sola edición, completa**. No va a la Microsoft Store: decidido el 28 de diciembre de 2026. Eso quita el paquete MSIX, la certificación y las funciones recortadas. A cambio, instalar, actualizar y sostener lo que depende de partes internas de Windows queda en manos de VEIL.

## 9.1 Sostener lo que Windows no garantiza

Todo viene incluido. Cuatro funciones usan partes de Windows sin contrato público: una actualización puede romperlas. Cada una lleva detección, reserva y apagado propios.

| Función | Depende de | Si deja de funcionar |
|---|---|---|
| Ocultar la barra de Windows | Las ventanas `Shell_TrayWnd` y `Shell_SecondaryTrayWnd` | Volver a mostrarla y seguir con el dock. Ofrecer autoocultarla con [`ABM_SETSTATE`](https://learn.microsoft.com/en-us/windows/win32/shell/abm-setstate), que sí está documentado |
| Bandeja | El árbol de UI Automation de Explorer | Botón que abre la bandeja de Windows |
| Anclados de la barra | El formato de `Taskband\Favorites` | Conservar los últimos leídos y ofrecer el catálogo de 5.1 |
| Escenas en el escritorio | La estructura de `Progman` | Fondo fijo; la escena sigue en la vista de reposo |

1. `src/compat.rs`: una función de solo lectura por fila que responde «funciona», «cambió» o «no está», con el build de Windows. Se ejecuta al iniciar y tras `TaskbarCreated`, fuera del hilo de ventanas.
2. Si algo cambió, usar la reserva, marcar la flor y explicarlo una vez. Nunca reintentar en bucle.
3. En Avanzado, la lista con su estado y un interruptor por función.
4. Guardar el último build comprobado. Si Windows se actualizó, repetir la comprobación **antes** de ocultar la barra.

**Prueba.** Unitarias con respuestas inventadas: clase inexistente, árbol vacío y formato dañado. En cada caso VEIL abre y la barra de Windows queda visible.

## 9.2 Icono y datos del ejecutable

1. La flor como icono, reconocible a 16 píxeles, en 16, 20, 24, 32, 48, 64 y 256. Dibujarla con `Canvas`, no con otro programa.
2. Nombre, versión y descripción en las propiedades del archivo, tomados de `Cargo.toml`.
3. **Comprobar primero.** En este equipo no está `rc.exe`, pero sí `cvtres.exe`, que el enlazador usa para admitir un `.res`. Un `build.rs` propio puede escribir ese archivo y pasarlo con `cargo:rustc-link-arg-bins`. No agregar una dependencia solo para esto.
4. Hoy no hay manifiesto: la escala se declara por código. Sumar uno con `PerMonitorV2`, `asInvoker` y Windows 10 y 11 como sistemas admitidos.

**Prueba.** El Explorador muestra el icono y la versión. Las capturas de `--preview` no cambian con el manifiesto.

## 9.3 Instalar, actualizar y quitar

**Archivos:** nuevos `src/setup.rs` y `src/bin/veil-instalar.rs`; `empaquetar.cmd`. Sin permisos de administrador y sin herramientas externas.

`empaquetar.cmd` compila `veil.exe` y `veil-scene.exe`, y después el instalador, que los lleva adentro con `include_bytes!`. Para que un `build` normal no lo exija, declararlo con `required-features = ["instalador"]`. Deja en `target\entrega\`:

- `VEIL-1.0.0.exe`, el instalador.
- `VEIL-1.0.0-portable.zip`, con un `portable.txt` vacío, que activa el modo de 2.1.
- `SHA256.txt`.

**Instalar**

1. Copiar a `%LOCALAPPDATA%\Programs\VEIL`.
2. Acceso directo en el menú Inicio con `IShellLinkW`.
3. Entrada en Aplicaciones instaladas: `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\VEIL` con `DisplayName`, `DisplayVersion`, `DisplayIcon`, `InstallLocation`, `UninstallString`, `EstimatedSize`, `NoModify` y `NoRepair`.
4. **Traer lo que ya usás.** Si hay una copia en uso o un `config.toml` en la carpeta de origen, ofrecer copiarlo a `%LOCALAPPDATA%\VEIL`. El original no se toca.
5. Iniciar con Windows: acceso directo en la carpeta de Inicio, solo si la persona lo acepta. Nada en `Run`.

**Actualizar**

1. Abrir un instalador más nuevo encima. Si es más viejo, avisar y preguntar.
2. Cerrar la copia abierta con `WM_CLOSE` a su dock: clase `VeilNative` con `WS_EX_NOACTIVATE`. Hoy ya sale por el mismo camino que «Salir de VEIL» y devuelve la barra. Esperar 5 s; si no responde, explicarlo y no matarla.
3. Renombrar los ejecutables viejos, copiar los nuevos y abrir. Si algo falla, volver a los viejos. La configuración no se toca: la migra 2.2.

**Quitar**

1. Devolver la barra de Windows **primero**, y recién después cerrar y borrar.
2. Quitar accesos, inicio automático y entrada de registro. Borrar solo los archivos que instaló, nunca la carpeta a ciegas.
3. Preguntar si conservar los ajustes de `%LOCALAPPDATA%\VEIL`. De fábrica, sí.
4. Un ejecutable no puede borrarse mientras corre: copiarse a `%TEMP%`, seguir desde ahí y dejar esa copia para la limpieza de Windows.

**Firma.** Sin firmar, Windows avisa que no reconoce el programa cuando alguien lo descarga, y el Control inteligente de aplicaciones puede bloquearlo. En tu equipo, compilado ahí mismo, no hace falta. Solo importa si lo vas a repartir; el certificado es pago.

**Actualizaciones automáticas:** fuera de la 1.0. Necesitan un sitio donde publicar y verificación de firma.

**Prueba.** `--carpeta <temporal> --simular` hace las copias ahí y lista los accesos y claves que crearía, sin crearlos. Unitarias: copia interrumpida, versión anterior y archivo en uso. La instalación real, en Windows Sandbox o en una cuenta de prueba, solo con permiso.

## 9.4 Primer minuto

Cuatro pasos, todos salteables. **Nada cambia en Windows hasta aceptarlo.**

1. **Elegí un estilo.** Cuatro perfiles vivos, con tu fondo.
2. **Traé tus aplicaciones.** Las de la barra de Windows, ya marcadas, y el catálogo de 5.1 para sumar otras.
3. **La barra de Windows.** Dejarla, ocultarla sola o reemplazarla. Con dibujo de cada opción y cómo volver.
4. **Listo.** Tres gestos: abrir el buscador, personalizar y salir.

Quien ya tiene un `config.toml` no ve la bienvenida. Iniciar con Windows se pregunta al segundo día de uso, no el primero. «Volver a ver la bienvenida» en Avanzado.

## 9.5 Accesibilidad

**Archivo:** nuevo `src/uia.rs`. Es la parte más grande de esta entrega.

1. Responder `WM_GETOBJECT` en `proc` con `UiaReturnRawElementProvider`. Implementar `IRawElementProviderSimple`, `Fragment` y `FragmentRoot` a partir de los objetivos que ya guardan `Panel`, `Targets` y el menú.
2. Nombre, tipo, estado y área de cada control. Patrones `Invoke`, `Toggle`, `RangeValue`, `ExpandCollapse` y `SelectionItem`.
3. Avisar cambios de foco y de valor. El buscador anuncia la cantidad de resultados.
4. Llegar a la barra y al dock con teclado: atajo para entrar, flechas, Enter y Esc.
5. Tamaño de texto (4.4), contraste alto, movimiento y transparencia reducidos ya respetados. Completar y probar.

**Prueba.** Recorrer con Narrador: abrir una app, cambiar de ventana, cambiar el volumen, editar un módulo y salir. Accessibility Insights sin errores en todas las superficies.

## 9.6 Privacidad

1. Página «Privacidad» en Personalización, con cada fuente, su interruptor y «Borrar datos»: ventanas, música, archivos, portapapeles, avisos y uso.
2. Sin cuenta ni telemetría. Todo queda en el equipo. Clima, si se incluye, es la excepción y se nombra.
3. Los informes de fallo se copian a mano (2.8). Nada se envía solo.

**Prueba.** Con todo apagado, VEIL no lee ninguna de esas fuentes. «Borrar datos» deja solo `config.toml` y los temas propios.

## 9.7 Ayuda y presentación

1. «Acerca de»: versión, build de Windows, créditos y licencias de las dependencias.
2. «Qué cambió» se abre una vez después de actualizar, con tres novedades como máximo.
3. README con seis capturas a 1920 × 1080: escritorio completo, buscador, música, personalización, tema claro y vista de reposo. Fondos, portadas y datos propios.
4. `docs/AYUDA.md`: cómo volver a la barra de Windows, dónde están los datos y qué hacer si algo falla.

## 9.8 Aguante

| Prueba | Aprobado si |
|---|---|
| 8 horas de uso normal | Memoria y objetos GDI no crecen más de 5 % desde la primera hora |
| 50 suspensiones y reanudaciones | Todo vuelve, sin duplicados |
| 20 reinicios de Explorer | Reserva, avisos y bandeja recuperados |
| Dos y tres monitores, 100, 125, 150 y 200 % | Medidas correctas, conectar y desconectar en caliente |
| Matar cada proceso en cualquier momento | La barra de Windows vuelve en menos de 2 s |
| Equipo con 8 GB y gráficos integrados | Los límites de 2.0 |
| Antivirus activo, cuenta sin administrador | Sin avisos ni elevación |
| Tres juegos en pantalla completa | Sin parpadeo ni pérdida de foco |

## 9.9 Si algún día lo compartís

Nada de esto hace falta para terminar la 1.0.

- **Idiomas.** Sacar los textos a `idiomas/es.toml`, incluidos al compilar, con `t("clave")`. Después inglés. Plurales, fechas y decimales según la región; quitar los días y meses fijos de `system.rs` y `panel.rs`. Actualizar `AGENTS.md`.
- **Nombre.** «VEIL» es una palabra común: comprobar que esté libre.
- **Licencia y firma.** MIT desde el 29 de diciembre de 2026. Falta firmar el ejecutable.
- **ARM64.** Compilar y probar en un equipo real.

## Condición para la 1.0

- [ ] Tablas de 2.0 y 9.8 completas, con el equipo usado
- [ ] Las cuatro funciones de 9.1 probadas con su reserva
- [ ] Narrador recorre las tareas de 9.5
- [ ] Cero fallos conocidos que pierdan datos, foco o la barra de Windows
- [ ] Instalación, actualización y desinstalación en una cuenta limpia
- [ ] Una semana de uso diario sin volver a la barra de Windows por necesidad
