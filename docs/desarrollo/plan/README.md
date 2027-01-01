# VEIL · Plan de la 0.8 a la 1.0

Escrito el 28 de diciembre de 2026 sobre la 0.7.0. **Las nueve entregas están implementadas al 29 de diciembre de 2026**; lo que falta comprobar está en [Recorrido](../ROADMAP.md). Cada entrega está pensada para que **otro modelo la ejecute** sin releer todo el proyecto: dice qué archivo tocar, qué clave agregar, cómo se hace y con qué prueba se da por terminada.

[Contrato actual](../SPEC.md) · [Arquitectura](../ARCHITECTURE.md) · [72 tareas](../BACKLOG.md) · [Recorrido](../ROADMAP.md)

## Orden

| # | Entrega | Versión | Qué vas a notar | Necesita |
|---|---|---|---|---|
| 1 | [Reproductor de música](01-reproductor.md) | 0.8 | Aparece solo cuando suena algo, con portada, título y avance | Nada |
| 2 | [Cimientos](02-cimientos.md) | 0.9 | Poco a la vista: carpeta propia, catálogo de acciones, varios atajos | 1 |
| 3 | [Menús y ajustes](03-menus-y-ajustes.md) | 0.10 | Menús de VEIL en lugar de los grises de Windows, ajustes con buscador, barra por módulos | 2 |
| 4 | [Temas, medidas y bordes](04-temas-y-medidas.md) | 0.11 | Ocho temas, bordes y sombras regulables, tamaño de texto y paneles | 2, 3 |
| 5 | [Lanzador y buscador](05-lanzador-y-buscador.md) | 0.12 | Todas las apps, orden por uso, errores de tipeo, cálculos y archivos | 2, 3 |
| 6 | [Fondos y escenas HTML](06-fondos.md) | 0.13 | Gestor de fondos por pantalla y fondos web interactivos | 2, 3, 4 |
| 7 | [Widgets y vista de reposo](07-widgets-y-reposo.md) | 0.14 | Reloj, notas y música en el escritorio; pantalla de reposo propia | 2, 3, 4 |
| 8 | [Controles, avisos y automatismos](08-control-y-avisos.md) | 0.15 | Mezclador, Bluetooth y brillo reales, espacios de trabajo, reglas | 2, 3 |
| 9 | [Versión final](09-version-final.md) | 1.0 | Instalador propio, bienvenida, accesibilidad, privacidad y aguante | Todas |

La 1 va primero porque es lo que hoy molesta y no depende de nada.

Después de la 1.3, el trabajo sigue en [lo que pidieron quienes ya lo usan](10-lo-que-pidieron-los-usuarios.md): la 1.3.1 y la 1.4.

**Una sola edición, completa.** VEIL no va a la Microsoft Store: decidido el 28 de diciembre de 2026. Ninguna función se recorta ni se compila aparte.

## Dónde está cada cosa que pediste

| Pedido | Puntos |
|---|---|
| Reproductor que aparece por gusto | 1.2 lo resuelve; 1.3 a 1.6 lo convierten en un reproductor de verdad |
| Mejorar los menús | 3.1 a 3.3 |
| Configuraciones especiales de los menús | 3.5 y 3.6 |
| Temas | 4.1, 4.2 y 4.8 |
| Tamaños | 4.4 y 4.5 |
| Bordes | 4.3 |
| Lanzador | 5.1 y 5.5 |
| Buscador | 5.2 a 5.4 y 5.6 a 5.9 |
| Gestor de fondos | 6.1 |
| Fondos HTML interactivos | 6.2 a 6.8 |
| Widgets de escritorio | 7.1 y 7.2 |
| Vista de bloqueo | 7.3 y 7.4 |
| Otras cosas potentes | Entrega 8 |
| Nivel de producto terminado | Entrega 9 |

## Límites que ninguna entrega puede saltarse

1. **La pantalla de bloqueo de Windows no se reemplaza.** Una aplicación puede cambiar su imagen y nada más. VEIL ofrece una vista de reposo propia que después pide el bloqueo real. Nunca dibuja un campo de contraseña.
2. **Cuatro funciones dependen de partes internas de Windows:** ocultar su barra, leer la bandeja, leer sus anclados y colgar una ventana del escritorio. Una actualización puede romperlas. Por eso cada una lleva comprobación y reserva en 9.1.
3. **Un fondo HTML cuesta memoria.** Medido con una página mínima: 8 procesos y 129 MB privados. Suspenderlo casi no la devuelve; hay que cerrarlo.
4. **Hay cosas sin API pública:** elegir la salida de audio, la luz nocturna, las insignias de otras apps y las tareas propias de sus menús. En esos casos VEIL abre Windows y lo dice. No se simula un interruptor. La 1.1 cambió esto para la salida de audio y la luz nocturna: [decisión 016](../ARCHITECTURE.md#decisión-016--resolverlo-adentro).

## Recetas ya probadas

Están en [`recetas/`](recetas/). Se compilaron y ejecutaron en Windows 11 build 26300 sin empaquetar. Son ejemplos sueltos: copiá la técnica, no el archivo.

| Receta | Qué demostró |
|---|---|
| [leer_multimedia.rs](recetas/leer_multimedia.rs) | Sesiones, estado, acciones admitidas, título y portada |
| [controlar_multimedia.rs](recetas/controlar_multimedia.rs) | Pausar y reanudar una sesión concreta, con aviso de cambio en 4 a 7 ms |
| [sesion_de_prueba.rs](recetas/sesion_de_prueba.rs) | Una sesión propia y silenciosa para ensayar sin tocar tu música |
| [imagen_en_memoria.rs](recetas/imagen_en_memoria.rs) | Portada desde memoria, recortada, con esquinas suaves y lienzo escalado |
| [buscar_archivos.rs](recetas/buscar_archivos.rs) | Índice de Windows por nombre: 20 resultados en 37 a 94 ms |
| [escena_html.rs](recetas/escena_html.rs) | Página local en una ventana, ratón reenviado, red bloqueada y suspensión |
| [avisos_sin_paquete.rs](recetas/avisos_sin_paquete.rs) | Leer los avisos de Windows sin paquete; el aviso de cambios no funciona |

También se comprobó, solo leyendo: 220 aplicaciones en `shell:AppsFolder` en 0,8 s; radios Wi-Fi y Bluetooth con acceso permitido; volumen por aplicación; recientes por aplicación; brillo del panel por WMI. **No se ejecutó ningún cambio** de radios, brillo, fondo ni imagen de bloqueo.

En cada punto, **Receta** significa probado, **Documentado** significa que existe la API pública pero no se ejecutó aquí, y **Comprobar primero** significa que el resultado puede obligar a cambiar el diseño.

## Reglas para el modelo que ejecuta

1. Leé `AGENTS.md`, `docs/desarrollo/SPEC.md`, esta página y **solo** el archivo de tu entrega.
2. Un punto por vez, en orden. Terminá cada uno con sus pruebas antes de abrir el siguiente.
3. Controles y mensajes en español con voseo y en inglés; documentación de desarrollo en español. Comentarios solo para lo que el código no dice.
4. Colores por rol de `Theme`; nunca un número suelto. Todo movimiento pasa por `motion::allowed`.
5. El hilo de ventanas no espera a nadie. Lo que consulta a Windows va a un hilo propio y avisa, como `monitor.rs`.
6. Una clave nueva lleva `#[serde(default = "…")]`, rango validado en `Config::parse`, línea en `config.example.toml`, fila en `SPEC.md` y control en Personalización. Hasta 3.4 no hay lugar para todos los controles: la entrega dice cuáles van.
7. En `Config`, las listas de tablas y las subtablas van **al final** del `struct`.
8. No agregues dependencias fuera de las que nombra tu entrega. Si hace falta otra, preguntá.
9. **Para probar en vivo, siempre `--aislado`** (punto 1.0). Hoy una segunda copia se cierra sola por el mutex; si se lo quitás sin el resto del punto 1.0, al arrancar restaura la barra de Windows y detiene al auxiliar de la copia que está en uso.
10. No cambies el fondo, la imagen de bloqueo, el volumen, las radios ni la reproducción de la persona como parte de una prueba. Usá la sesión silenciosa, una carpeta temporal o un valor leído.
11. No detengas procesos que no iniciaste. Las capturas son solo de ventanas de prueba.
12. Si un paso no funciona como dice el plan, escribí qué pasó y proponé. No lo tapes con un valor fijo.
13. No hagas commit ni publiques sin pedido expreso.

**Terminado** quiere decir: pruebas nuevas y anteriores en verde, clippy sin avisos, vista previa revisada a ojo en claro y oscuro, prueba en vivo aislada, `SPEC.md`, `ARCHITECTURE.md` y `README.md` al día, y una lista de lo que no se pudo probar.

```powershell
.\build.cmd fmt --check
```

```powershell
.\build.cmd clippy --locked -- -D warnings
```

```powershell
.\build.cmd test --locked
```

```powershell
.\build.cmd run --locked -- --preview
```

## Instrucción para pegar al otro modelo

Cambiá el número y el archivo en cada entrega.

> Trabajás en VEIL, un dock y barra superior para Windows 11 en Rust. Leé `AGENTS.md`, `docs/desarrollo/SPEC.md`, `docs/desarrollo/plan/README.md` y `docs/desarrollo/plan/01-reproductor.md`. Ejecutá la entrega 1 completa, punto por punto y en orden. Cumplí las reglas del README del plan. Antes de cada punto, confirmá que los nombres de funciones que cita siguen existiendo; si cambiaron, seguí el código y anotá la diferencia. Después de cada punto corré las pruebas y decime qué cambió, qué probaste y qué no pudiste probar. Si un punto dice «Comprobar primero», hacé esa comprobación y mostrame el resultado antes de construir encima. No hagas commit.

## Antes de empezar

El árbol tiene la 0.6 y la 0.7 sin confirmar en Git. Conviene guardar ese estado para poder volver atrás si una entrega sale mal. Es decisión tuya: el plan no lo hace por su cuenta.

## Decisiones que son tuyas

| Cuándo | Decisión | Propuesta |
|---|---|---|
| Antes de la 5 | Buscar archivos encendido o apagado al instalar | Confirmado por Danro el 28/12/2026. Encendido desde el inicio |
| Antes de la 6 | Aceptar WebView2 como excepción a «todo en Rust» | Confirmado por Danro el 28/12/2026. Sí, solo para fondos HTML en un proceso aparte y opcional. Actualizar `AGENTS.md` y el README |
| Al terminar | Compartirlo con otras personas | Recién ahí hacen falta idiomas, firma y licencia (9.9) |
