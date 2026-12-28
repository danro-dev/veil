# Entregas

## 0.1 · Prototipo local

- [x] Render QML flotante, iconos reales, agrupación y menús.
- [x] Paleta Material, reloj, tres densidades y recarga de TOML.
- [x] Pruebas locales de configuración, render y ventanas.
- [ ] Confirmar con el usuario la convivencia con RustyFiles, el foco con clic real y pantalla completa.

## 0.2 · Uso diario

- [ ] Autoocultamiento inteligente: si una ventana cubre el área, retraer el dock; revelar al acercar el cursor sin bloquear la barra de tareas. Desactivar desde el menú.
- [ ] Comparar eventos WinEvent con el sondeo actual. Medir 5 minutos en reposo y 30 cambios de foco. Objetivos iniciales: <0,5 % de CPU global y <60 MiB RSS. Revisar el stack si no se alcanzan.
- [ ] Resolver aplicaciones por AppUserModelID y ruta. Evitar duplicados al abrir apps empaquetadas. Probar Explorer, Terminal y navegadores con varios perfiles.
- [ ] Agregar navegación por teclado, etiquetas accesibles y movimiento reducido del sistema.

## 0.3 · Personalización

- [ ] Anclar, quitar y arrastrar con persistencia en configuración de usuario independiente.
- [ ] Editor visual con vista previa, restauración, iconos monocromáticos opcionales y exportación de temas sin ejecutables.
- [ ] Probar dos monitores a 100/125/150 %, cambios de pantalla principal y desconexión en caliente.

## Posterior

Barra superior, panel de control y launcher compartirán los tonos y curvas del dock. Evaluar miniaturas DWM, atajos globales y escritorios virtuales en prototipos separados. Antes de publicar: licencias, instalador, desinstalación limpia y pruebas de recuperación.
