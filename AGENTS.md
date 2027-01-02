# VEIL

- La interfaz va en inglés, que es el idioma de fábrica, y en español. El texto se escribe en español dentro de `tr!` o `say!` y su versión en inglés va en `src/lang/en.rs`; una prueba falla si falta alguna. [Cómo se agrega un texto](docs/desarrollo/ARCHITECTURE.md#decisión-017--dos-idiomas-un-solo-original).
- El README, la guía, la ayuda y las escenas se mantienen en los dos idiomas. La documentación de desarrollo, en español. Revisar `docs/desarrollo/SPEC.md` antes de cambiar el comportamiento.
- Mantener la aplicación en Rust, con WebView2 permitido únicamente en `veil-scene.exe`, un proceso opcional aparte y sin red, para los fondos HTML y para abrir las páginas que escribe el asistente, y aislar la integración con Windows. Usar roles de la paleta y respetar `motion`.
- No ocultar Explorer, registrar inicio automático ni cambiar otros docks como efecto de las pruebas.
- Ejecutar `build.cmd test --locked` y `build.cmd run --locked -- --preview` en Windows. Las capturas locales no se versionan.
