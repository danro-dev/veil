# Entrega 5 · Lanzador y buscador (0.12)

[Volver al plan](README.md) · Tareas A03, G03, G04, G05, G06

El buscador actual exige que cada palabra aparezca tal cual, ordena alfabéticamente y solo conoce los accesos directos `.lnk` del menú Inicio. Las aplicaciones de la Store no están, «vsc» no encuentra Visual Studio Code y lo que abrís todos los días no sube.

## 5.1 Todas las aplicaciones

**Documentado; lectura comprobada:** 220 elementos en 0,8 s, la primera vez. **Archivo:** nuevo `src/apps.rs`, que reemplaza `catalog()` de `src/search.rs`.

1. Recorrer `shell:AppsFolder` con `BHID_EnumItems` en un hilo. Nombre con `SIGDN_NORMALDISPLAY`, identificador con `SIGDN_PARENTRELATIVEPARSING`. `app_id` en `src/shell.rs` ya abre un elemento de ahí.
2. Lanzar `shell:AppsFolder\<identificador>`; `ShellExecuteExW` lo admite y `execute` no cambia.
3. Sumar los `.lnk` que no estén por nombre y destino. Ante dos iguales con destinos distintos, mostrar la carpeta para diferenciarlos.
4. Descartar desinstaladores, manuales y enlaces web: destino que no sea ejecutable, o nombre que empiece por «Uninstall», «Desinstalar» o «Readme». Regla visible y con prueba.
5. Guardar en `cache/apps.toml` nombre, identificador y fecha. Abrir con eso y actualizar detrás.
6. Volver a leer cuando `SHChangeNotifyRegister` avise cambios en Inicio, o si pasaron 10 minutos al abrir.
7. Iconos por demanda y solo los visibles. `Cache` admite hoy 300: subir a 600 y descartar el menos usado, no vaciar.

8. **Poder fijarlas.** `pinned` admite hoy solo rutas a `.exe` y `.lnk`: guardar otra cosa deja un archivo que VEIL después rechaza. Las empaquetadas, cuyo identificador contiene `!`, se guardan como `shell:AppsFolder\<identificador>`; ampliar la validación de `Config::parse` a ese formato y la tabla de `SPEC.md`.
9. Crear su entrada con `app_id`, no con `shortcut`: así `key` coincide con la de sus ventanas abiertas. Las demás se fijan por su `.lnk` o `.exe`, como hoy.

**Prueba.** Fijar una app empaquetada, reiniciar y abrirla: un solo icono, con su indicador. Unitarias de duplicados y descarte. Abrir el buscador antes de que termine la lectura: responde con lo que haya.

## 5.2 Encontrar mal escrito y ordenar por uso

**Archivo:** nuevo `src/rank.rs`, sin nada de Windows.

`score(consulta, nombre, palabras) -> Option<i32>`, sobre texto ya pasado por `fold` (sumar «ñ» → «n»):

| Coincidencia | Puntos | Ejemplo |
|---|---|---|
| Nombre exacto | 1000 | `spotify` |
| Empieza así | 850 | `spot` |
| Cada palabra es comienzo de otra | 700 | `vis cod` |
| Iniciales, también de palabras compuestas | 650 | `vsc`, `ps` → PowerShell |
| Contiene | 450 | `studio` |
| Sinónimo del catálogo | 400 | `vidrio` → desenfoque |
| Letras en orden, menos 8 por hueco | hasta 350 | `vscd` |
| Un error; dos si tiene más de 7 letras | 250 | `spotfy`, `calculadroa` |

Sumar `40 · ln(1 + usos)`, con tope de 160, donde cada uso vale la mitad cada 14 días. Más 60 si se abrió en la última hora y más 30 si ya tiene ventana. Desempate por largo del nombre y después alfabético.

1. Errores con distancia de Damerau: letra de más, de menos, cambiada o dos invertidas. Solo desde 4 letras y si las demás reglas dieron menos de 5 resultados.
2. `uso.toml`: identificador, puntaje acumulado y fecha. **Solo aplicaciones y acciones; nunca lo que escribiste ni títulos.** Interruptor y «Borrar historial».
3. Aprender la elección: si para `co` elegís siempre Visual Studio Code, sube para ese comienzo. Guardar solo las dos primeras letras.
4. Resaltar en el resultado las letras que coincidieron.
5. Mantener la garantía actual: una fila que desaparece no le cede su lugar a otra al pulsar Enter.

**Prueba.** Tabla de 30 consultas con su primer resultado esperado, incluidas `cod`, `vsc`, `calculadora`, `spotfy` y `excel 2016`. Mil nombres en menos de 5 ms.

## 5.3 Prefijos

| Prefijo | Hace | Ejemplo |
|---|---|---|
| `=` | Calcula. Enter copia | `=12*8` → 96 |
| `>` | Acciones de VEIL y de Windows | `>oscuro` |
| `/` | Archivos (5.4) | `/informe` |
| `@` | Ventanas abiertas | `@factura` |
| `:` | Emojis y símbolos | `:corazon` |
| `?` | Web, en tu navegador | `?clima` |

1. Función pura `route(&str) -> (Mode, &str)`. Sin prefijo, si el texto entero es una operación válida, mostrar el resultado arriba igualmente.
2. Calculadora en `src/calc.rs`: analizador propio por precedencia para `+ - * / ^ %`, paréntesis, `raiz`, `sen`, `cos`, `ln`, `pi`. Coma o punto decimal. Porcentaje como se usa a mano: `200 + 10%` da 220. Unidades básicas de longitud, peso, temperatura y datos. Sin moneda: exigiría red.
3. Divisiones por cero y desbordes muestran «No se puede calcular», nunca `inf`.
4. Emojis en una tabla incluida, con nombres en español. Enter copia; pegar por vos mandaría teclas a otra ventana.
5. Web: motor elegido en Ajustes. Se abre **al pulsar Enter**; no se envía nada mientras escribís.
6. Al dejar el cuadro vacío, una línea con los prefijos disponibles.

**Prueba.** Cuarenta expresiones, incluidas `2+2*2`, `-3^2`, `0,1+0,2`, `50%`, `1/0`, paréntesis sin cerrar y un texto con comillas.

## 5.4 Archivos

**Receta:** [buscar_archivos.rs](recetas/buscar_archivos.rs). Las URL `search-ms:` por la Shell devolvieron cero resultados en la prueba; la consulta directa al índice funcionó. Usar esa.

1. Nuevo `src/files.rs` con un hilo propio y la conexión abierta. Solo lectura. Espera de 120 ms desde la última tecla y descarte de respuestas viejas por número de consulta.
2. **No armar la consulta con el texto crudo.** Mantener `clean`: letras, números, espacio, punto y guion. Comillas y comodines se descartan. Es una lista de permitidos; no convertirla en una de prohibidos.
3. Por nombre desde 2 letras, 20 resultados. Contenido, solo con `//` y `CONTAINS`.
4. Encendido la primera vez que se usa `/`, con una frase: «Usa el índice de Windows. No sale de tu equipo.»
5. Acciones: abrir, mostrar en carpeta con `SHOpenFolderAndSelectItems`, copiar ruta. Un `.exe` encontrado así pide confirmación.
6. Si el servicio está detenido o falla: «La búsqueda de Windows está apagada» y enlace a su configuración.
7. Carpetas excluidas en Ajustes.

## 5.5 Lanzador

**Archivo:** nuevo `src/launcher.rs`, `Page::Launcher`, sobre las mismas filas del buscador.

```text
┌──────────────────────────────────────────────┐
│  🔍  Buscar aplicaciones, archivos, acciones  │
│  Fijadas                                      │
│  ▢ ▢ ▢ ▢ ▢ ▢                                  │
│  Usadas últimamente                           │
│  ▢ ▢ ▢ ▢ ▢ ▢                                  │
│  Todas · A B C D …                            │
│  ▢ ▢ ▢ ▢ ▢ ▢                                  │
│  usuario                  suspender · apagar  │
└──────────────────────────────────────────────┘
```

| Clave en `[launcher]` | Valores | Fábrica |
|---|---|---|
| `style` | `card`, `full`, `list` | `card` |
| `columns` | 4–10 | 6 |
| `icon` | 32–96 | 48 |
| `labels`, `recent`, `letters` | sí o no | sí |
| `position` | `center`, `dock`, `corner` | `center` |
| `width`, `height` | 480–1200, 400–900 | 720, 600 |

1. Escribir en cualquier momento pasa a buscar. Borrar vuelve al mismo lugar de la grilla.
2. **Grupos:** arrastrar una aplicación sobre otra crea una carpeta con nombre editable. Guardar en `[[launcher.groups]]`.
3. Arrastrar al dock la fija. Clic derecho abre el menú de 3.2.
4. Letras a la derecha, para saltar.
5. Solo dibujar las filas visibles, con desplazamiento continuo.
6. Abrir con la flor (clic, configurable), con atajo o desde el menú. **No tomar la tecla Windows:** reemplazar Inicio no tiene vía admitida.
7. A pantalla completa, fondo con cristal y salida con Esc o clic en vacío.

**Prueba.** Con 220 y con 1000 aplicaciones: primer cuadro en menos de 80 ms y recorrido sin saltos. Teclado completo: flechas en grilla, Inicio, Fin y letras.

## 5.6 Más acciones sobre cada resultado

→ o `Ctrl + Enter` abre el menú de 3.1 para esa fila: administrador, carpeta, fijar, copiar ruta, cerrar ventana, mover a monitor. Al pie, siempre, «Enter abre · → más opciones».

## 5.7 Portapapeles

Apagado de fábrica. **Documentado:** `AddClipboardFormatListener`.

1. Solo texto, 50 entradas, en memoria. Se borra al salir y al bloquear.
2. **Respetar lo que las aplicaciones marcan como privado:** no guardar si existe `ExcludeClipboardContentFromMonitorProcessing` o si `CanIncludeInClipboardHistory` vale 0. Los gestores de contraseñas usan esas marcas.
3. Fijar, borrar uno, borrar todo, pausar 10 minutos y excluir aplicaciones.
4. No reemplaza a `Win + V`: ofrecerlo si preferís el de Windows.

## 5.8 Ventanas

- Cerrar una fila con `Supr` pide el cierre normal, no lo fuerza.
- `@` agrupa por monitor y muestra miniatura de la seleccionada.
- Cambiador opcional con `Alt + Espacio` sostenido, si está libre: lista por uso reciente. No tocar `Alt + Tab`.

## 5.9 Estados

| Estado | Se ve |
|---|---|
| Leyendo aplicaciones | Resultados guardados y una línea fina de avance |
| Sin resultados | «Nada con *spotfi*» · Buscar en la web · Buscar en archivos |
| Archivos tardando más de 300 ms | «Buscando archivos…», sin mover lo que ya está |
| Fila que desapareció | Selección vacía, como hoy |

Las filas nuevas se agregan debajo de la selección. Nada se mueve bajo el dedo que va a pulsar Enter.
