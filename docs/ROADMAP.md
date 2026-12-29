# VEIL · De dock a escritorio

## 0.5 · Geometría de ventanas y controles

Reserva superior de 36 px, acceso directo por ventana, redes de VEIL y ocultamiento inferior reversible. Ver [medición y límites](BARRA-WINDOWS.md). La paridad con la bandeja de terceros y las pruebas de recuperación siguen abiertas.

## Prioridad 0.4 · Barra de Windows

La [matriz de 42 funciones](BARRA-WINDOWS.md) precede al reemplazo de Explorer. La versión 0.4 se ejecuta junto a la barra original. El avance de los paneles, los grupos y la bandeja se registra por separado de las pruebas en hardware y de las interfaces que dependen de terceros.

**Demo 0.3:** desde el editor, pulsar `Ctrl+Alt+O`, escribir «Chrome», reconocer dos ventanas distintas, elegir la correcta y regresar al editor al cancelar. Repetir con el dock oculto.

## Estado de la entrega 0.3

- **Implementado:** identidad por ventana y monitor, atajo reasignable con conservación del anterior ante conflicto, búsqueda unificada, acciones, selección estable y retorno al origen (A01, B01–B03, G01–G02). La identidad de espacios queda pendiente del proveedor.
- **Adelantado de la entrega 2:** cuadrícula paginada, miniaturas DWM y búsqueda al escribir (C01–C03). Falta el mapa espacial, la validación de contenido protegido y DPI mixto y completar accesibilidad de ajustes.
- **Validación local:** 10 pruebas automatizadas, formato y Clippy. Se registraron cinco miniaturas en la prueba de escritorio y se liberaron al filtrar y cerrar. El registro del atajo funcionó. La apertura programática desde segundo plano no obtuvo el foco; el origen permaneció activo. Pendiente probar el atajo físico y medir las 30 repeticiones, incluida la devolución efectiva del foco.

[Versión actual](SPEC.md) · [Galería y fuentes](REFERENCIAS.md) · [72 tareas con criterios de aceptación](BACKLOG.md)

## Punto de partida

La 0.2 ofrece un dock, una barra opcional y cinco pestañas en una ventana. La búsqueda, las acciones multimedia y el control del hardware tienen alcances distintos. La vista actual de ventanas es una lista. Todavía no hay un gestor de mosaico integrado, una vista espacial ni una relación entre espacios y barra.

La referencia de interacción principal es end-4. Hyprland guía la gestión de ventanas y macOS el comportamiento del dock. Mantener Rust y Windows 11. **Propuesta:** que VEIL funcione por sí mismo y que un gestor opcional pueda aportar funciones adicionales de espacios y mosaico. Evaluar GlazeWM antes de decidir. No modificar los anclados de Explorer ni exigir retirar RustyFiles.

## Secuencia de trabajo

Las 25 tareas P0 se dividen en cuatro entregas comprobables. Las tareas de investigación se cierran con evidencia de viabilidad o una alternativa explícita. Las fechas y la elección de un gestor quedan abiertas.

| Entrega propuesta | Tareas de [la lista](BACKLOG.md) | Demostración para avanzar |
|---|---|---|
| **1 · Una entrada, una búsqueda** | A01, B01, B02, B03, G01, G02 | Atajo configurable → consulta → dos ventanas y una acción «Abrir» claramente distintas. Esc restaura el foco. Si se cierra una ventana, la selección no salta a otra. |
| **2 · Reconocer dónde estás** | B04, C01, C02, C03, E02, J01, J02 | Abrir en la pantalla correcta, ver las posiciones, escribir sin cambiar de pestaña y volver al mapa. Usar miniaturas si la prueba DWM funciona; alternativa de título e icono. Foco visible en claro y oscuro. |
| **3 · Probar espacios y convivencia** | C04, D01, E01, L01, L02 | Comparar modo independiente y con gestor. Detectar espacios soportados, perder la conexión sin perder el dock y recuperar el área útil al salir. Documentar qué acciones están disponibles en cada caso. |
| **4 · Validar el uso diario** | A02, A03, A04, A05, A06, F01, F02 | Probar 25 anclados, perfiles y web apps; reiniciar Explorer; medir reposo, foco y hover. Probar maximizar, solapamiento parcial, F11 y retorno desde un juego. |

### Primera entrega: diseño de la interacción

```text
Editor con foco
  └─ Atajo elegido → Vista general del monitor de origen
        ├─ Escribir → Ventanas abiertas · Aplicaciones · Acciones
        │    ├─ Enter sobre una ventana → enfocar esa ventana
        │    ├─ Enter sobre «Abrir» → iniciar una instancia
        │    └─ Borrar la consulta → recuperar selección y posición
        └─ Esc → cerrar y devolver el foco al editor
```

Usar primero la lista actual para demostrar el circuito de teclado. La segunda entrega cambia la presentación a un mapa de ventanas sin volver a implementar búsqueda, foco ni acciones. No registrar una combinación reservada ni enviar texto a la ventana anterior al abrir.

### Decisión técnica que condiciona el mosaico

| Resultado de la prueba | Comportamiento de VEIL |
|---|---|
| Windows aporta solo contexto del escritorio actual | Agrupar por monitor. Mantener búsqueda, foco y acciones locales. No dibujar espacios ficticios. |
| El gestor expone estado y eventos, pero no permite determinada operación | Mostrar solo operaciones verificadas. Identificar la función que requiere el gestor. |
| El gestor permite foco, movimiento y confirmación | Habilitar indicadores interactivos y arrastre. Pasar después a reglas y disposición principal + pila. |
| El gestor desaparece o su versión no es compatible | Deshabilitar sus acciones, descartar destinos obsoletos y volver al modo independiente. |

## Después de las cuatro entregas

1. **Mosaico y barra:** C05–C06, D02–D05 y E03–E05. Mover una terminal entre espacios desde la vista general y verificar el indicador en cada monitor.
2. **Dock y tareas rápidas:** F03–F06, G03–G05, H01–H06 e I01–I04. Elegir una miniatura y cambiar el volumen sin abrir Configuración ni perder la tarea activa.
3. **Personalización y accesibilidad:** B05–B06, J03–J06, K01–K04 y L03–L05. Comparar los tres perfiles con el mismo escritorio y validar teclado, lector de pantalla, contraste y reversión.
4. **Opcionales:** D06, E06, G06, I05–I06, K05–K06 y L06. Evaluar por separado privacidad, permisos, compatibilidad y mantenimiento.

## Cómo evaluar el progreso

- **Interacción:** contar pasos, selecciones incorrectas, pérdida de foco y ventanas duplicadas. En 30 repeticiones de la demo, objetivo de cero activaciones incorrectas.
- **Rendimiento:** conservar como objetivos iniciales menos de 60 MiB RSS y 0,5 % de CPU global en reposo durante cinco minutos. Publicar equipo, monitores, ventanas, configuración y p95 de latencia. Las muestras de 15 segundos anteriores no son una validación.
- **Calidad visual:** registrar las ocho situaciones de la [galería](REFERENCIAS.md) y probar interrupción de animaciones con teclado y puntero. Evaluar con luz, oscuridad, fondos saturados y movimiento reducido.
- **Recuperación:** cerrar VEIL y verificar que Windows conserva el área útil, los anclados y los atajos originales. Ejecutar la misma prueba sin el gestor opcional.
