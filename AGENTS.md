# VEIL

- Mantener los controles y la documentación en español. Revisar `docs/SPEC.md` antes de cambiar el comportamiento.
- Mantener toda la aplicación en Rust y aislar la integración con Windows. Usar roles de la paleta y respetar `motion`.
- No ocultar Explorer, registrar inicio automático ni cambiar otros docks como efecto de las pruebas.
- Ejecutar `build.cmd test --locked` y `build.cmd run --locked -- --preview` en Windows. Las capturas locales no se versionan.
