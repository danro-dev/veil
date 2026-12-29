# VEIL

- Mantener los controles y la documentación en español. Revisar `docs/desarrollo/SPEC.md` antes de cambiar el comportamiento.
- Mantener la aplicación en Rust, con WebView2 permitido únicamente para fondos HTML en un proceso opcional aparte, y aislar la integración con Windows. Usar roles de la paleta y respetar `motion`.
- No ocultar Explorer, registrar inicio automático ni cambiar otros docks como efecto de las pruebas.
- Ejecutar `build.cmd test --locked` y `build.cmd run --locked -- --preview` en Windows. Las capturas locales no se versionan.
