# Instrucciones para el modelo implementador

> **Plan vigente** · [Rune v2 1:1](tasks/plan.md) y [tareas](tasks/todo.md). La exportación v2 sustituye los estudios y la selección A/B de H1–H2. Las instrucciones anteriores de abrir o ampliar prototipos retirados quedan como historial. Se conservan las pruebas funcionales y de migración.

## Antes de tocar archivos

1. Leer AGENTS.md, CLAUDE.md, CONTEXT.md, los ADR vigentes disponibles y los tres documentos de esta carpeta. DESIGN.md y parte de docs/adr son locales. Consultar el checkout principal del mismo repositorio si faltan. Registrar SHA, diferencias y decisiones aplicables. No escribir en otro checkout.
2. Empezar por la primera fila pendiente de [la secuencia](README.md). En H0–H2 limitar cambios a estudios HTML, datos ficticios, pruebas del prototipo y documentación. Nada en Cargo, web, sdk, empaquetado o Rust. El HTML inicial solo cubre parte de H1. No declarar aprobada ninguna dirección por existir un prototipo.
3. Elegir un escenario y una superficie. Escribir antes de programar qué se conserva, qué cambia, archivos previstos, prueba que lo distinguirá y cómo revertir. No mezclar rediseño, cambio de motor, refactor de dominio y retirada en una entrega. Mantener GPUI utilizable tras cada paso.
4. Si el usuario no ha autorizado las dependencias, features, cambios de crates, movimientos de módulos, API pública o grandes refactors, presentar en R0 un único paquete de decisiones concreto según CLAUDE.md. Incluir revisión de Rune, dependencias transitivas relevantes, coste de build, destino, alternativa de editor y ADR afectados. No cambiar toolchain, configuración, justfile ni CI por iniciativa propia. Resolver contradicciones con ADR antes de ejecutar el cambio afectado.
5. Conservar GPUI como referencia funcional. Una diferencia deliberada de UX necesita una ficha aprobada con comportamiento sustituto. Si se desconoce una interacción, reproducirla, localizar el manejador y añadir prueba. No suprimir funciones, habilitar controles inertes ni inventar acciones para completar capturas.

## Registro y pruebas

Crear un registro en esta carpeta al iniciar H0. Una entrada por escenario con ID, estado, versión, plataforma, datos de prueba, enlace a diseño, prueba y resultado, desviaciones, riesgo, reversión y siguiente tarea. Estados permitidos pending, characterized, html-reviewed, native-tested, accepted y blocked. Solo avanzar con evidencia. Una plataforma no probada queda pendiente. Si hay bloqueo describir reproducción y continuar con escenarios independientes.

Completar [commands.csv](commands.csv) sin renombrar IDs. Contrastar APP_COMMANDS, actions.rs, app_menu.rs, keymap.rs y environment_shell/app_command_actions.rs. Inventariar aparte gestos o entradas sin ID. Comprobar origen aplicable entre Key, Palette, Menu, Cli, Api y Extension, contexto válido e inválido, atajo personalizado y conflicto. Preservar ClientCommand::Declare, PerformRequested y respuesta de comando desconocido. Mantener una sola definición funcional del catálogo. El CSV es evidencia, nunca fuente de código. Si cambia el catálogo reconciliar altas y bajas antes de aceptar M4.

Para cada funcionalidad aplicar este orden.

1. Reproducir el caso en GPUI con fixture determinista. Añadir prueba de caracterización junto al propietario actual. Comprobar el resultado observable, no el árbol interno de GPUI.
2. Aprobar la ficha HTML y sus recorridos. Capturar tema claro y oscuro, ventana normal y compacta, estado de error y foco. Usar datos sintéticos sin credenciales ni historial real.
3. Probar transiciones puras y contratos con un doble de RuntimeClient. Consultar krad-ui/src/fake_client.rs y environment_shell/runtime_view/view_model/tests.rs. Cubrir snapshot, delta, desconexión, duplicado, respuesta fuera de orden, cambio de run y destino cerrado. Nunca reutilizar un cursor de otra ejecución.
4. Integrar Rune con la menor superficie posible. Verificar posición, tipo, nombre accesible, estado, foco y acción con árbol y entrada scriptada según la revisión fijada. Capturar PNG con fuentes, escala, reloj y datos fijos. Comparar Rune con HTML aprobado para diseño y con GPUI para conducta. Toda diferencia de geometría, truncamiento o estado requiere explicación. No actualizar imágenes de referencia automáticamente para ocultar fallos.
5. Repetir en ventana real para IME, teclado internacional, drag, portapapeles, menús, lectores de pantalla, escalado entre monitores, permisos, alertas, suspensión y cierre. Verificar macOS, Windows con WSL cuando corresponda y Linux con los servidores gráficos soportados. No extrapolar un resultado headless a integración nativa.
6. Ejecutar verificaciones del repositorio. Con Rust usar nightly fijado, fmt por crate, clippy con todos los flags de CLAUDE.md y pruebas dirigidas. Con Cargo.toml usar taplo fmt y cargo tree -i gpui-pre -e normal --workspace mientras exista GPUI. Ejecutar just ui-coupling y comprobar también el candidato por separado, ya que el objetivo actual inspecciona la UI existente. Revisar árbol normal de ambos binarios y CLI sin escritorio. Aplicar la lista previa al commit solo cuando se haya pedido commit.
7. Actualizar registro con comandos ejecutados, resultados y plataformas sin comprobar. Nunca marcar accepted con pruebas omitidas o simulaciones que sustituyan una validación de integración.

## Límites que no se negocian en una implementación parcial

- Tipos de Rune únicamente en el frontend aprobado y su arranque. Cero dependencias gráficas en domain, protocol, palette, client, runtime, session, term o pty. No introducir acceso directo de la nueva UI a chat, repo, host o agents. Un solo propietario de cada dato. No clonar enums de dominio, el protocolo ni estructuras persistidas.
- Conservar edición de ajustes por el flujo existente y preferencias de vista por snapshot y krad-store. Revisar persisted_layout/view_preferences.rs. Sin escrituras directas a settings, estado de sesiones, credenciales o archivos del runner. No introducir sincronización doble de perfiles.
- Mantener límites de permisos, destinos remotos, semántica de primera respuesta y confirmaciones destructivas. Las pruebas de merge, eliminación, pago, envío, webhooks y actualización usan entornos aislados o dobles. No registrar prompts, terminales, secretos, rutas privadas ni datos del usuario.
- Sin cambios de protocolo, daemon nuevo, sustitución de Ghostty, reescritura de Krad Web o migración del editor al runtime dentro de este alcance. Prohibido resolver una carencia con un fork permanente sin decisión de mantenimiento. Si Rune no ofrece una función esencial, documentar prueba mínima y mantener GPUI.

## Medición antes del cambio

Propuesta de umbrales para validar en H0, sin resultados asumidos. Misma máquina, SO, GPU, fuente, escala, build release y fixture. Separar caché fría y caliente. Medir cinco lanzamientos y cinco recorridos de 60 s por escenario. Registrar mediana de arranque hasta interacción, RSS estable y pico, CPU en reposo, p95 de entrada hasta pintura, p95 de frame y frames perdidos. Guardar evidencia sin contenido de usuario.

| Carga sintética | Qué comprobar |
|---|---|
| 20 sesiones, 3 esperas, 2 hosts y 4 paneles | Cambios de foco y modo, espera visible, ningún proceso duplicado |
| 10 000 mensajes de altura variable y streaming al final | Scroll anclado, acceso al último turno y memoria al cerrar |
| 4 terminales con trazas ANSI repetibles y resize continuo | Misma cuadrícula final, ninguna tecla perdida y vuelta a reposo |
| Archivo de 50 000 líneas y diff de 5 000 líneas | Tiempo de primer texto, buscar, editar, seleccionar y deshacer |
| 30 ciclos de apertura y cierre, reconectar durante el último | Liberar suscripciones, ventanas, imágenes y tareas, sin crecimiento sostenido |

Bloquear por cualquier pérdida de datos, duplicado de efectos, bloqueo, permiso incorrecto o regresión funcional crítica. Investigar y repetir toda regresión superior al 10 % en mediana de arranque, RSS o p95 frente a GPUI. No promover sin resolverla o documentar una excepción aprobada. Registrar el presupuesto de frame del monitor real. Si la referencia ya falla, documentar el defecto por separado.

## Activación, vuelta atrás y retirada

**Ensayo aislado.** Usar una copia sintética compatible con la versión anterior. Con GPUI guardar entornos, sesiones locales y remotas, pestañas, splits, notas, temas, atajos y ajustes. Cerrar limpiamente. Abrir en Rune, editar y cerrar. Reabrir en GPUI y después Rune. Comparar valores semánticos, orden, referencias, permisos y recuperación tras cierre abrupto. Verificar que la segunda instancia es rechazada. No prometer que los procesos locales sobreviven al cierre.

**Compatibilidad.** Por defecto mantener el formato. Si una nueva preferencia es indispensable, proponer aparte un campo opcional con valor por defecto y probar lectura antigua y nueva, incluida reescritura por la versión anterior. Si esta pierde información importante, posponer la preferencia o aislarla en almacenamiento reversible aprobado. Sin renombrar ni borrar datos durante la convivencia. Ensayar restauración en copia antes de distribuir.

**Distribución.** Primero builds internos separados. Después candidato voluntario por plataforma con selector de arranque reversible y ruta documentada para volver incluso si Rune no abre. Un solo frontend por proceso. El selector es una propuesta para M5, no una opción existente. Comunicar cambios en ubicación de comandos, funciones conocidas, datos compartidos, cómo reportar un fallo y cómo volver. Mantener GPUI por defecto hasta completar V01–V12, comandos, empaquetado, firma, actualización y vuelta atrás en cada plataforma.

**Incidente.** Detener promoción. Si la ventana responde, guardar buffers, comprobar trabajo activo y cerrar con el flujo habitual. Si falla, comprobar que el proceso anterior terminó y liberó el bloqueo. Arrancar la compilación GPUI compatible sobre el mismo perfil validado. Si hay daño, conservar el original y recuperar en copia sin sobrescribir trabajo posterior. Revisar sesiones, cambios sin guardar recuperables, conexiones y ajustes. Reproducir con fixture, añadir regresión y repetir el ensayo antes de reactivar.

**Retirada.** Proponer Rune por defecto tras piloto real documentado. Mantener una versión estable completa con retorno antes de plantear eliminación. Registrar responsable y revisión de salida por plataforma. Verificar que ningún canal soportado, cliente activo conocido, instalador ni herramienta sigue necesitando GPUI mediante inventario de distribución, informes del piloto y métricas existentes autorizadas. Ausencia de telemetría no demuestra uso cero. Si falta evidencia, mantener compatibilidad y fijar revisión con el responsable.

En entrega independiente y autorizada retirar frontend antiguo, selector temporal, gpui-kit, gpui-fps, overrides de perfiles y activos exclusivos. Migrar antes pruebas útiles. Revisar Cargo.lock, licencias, empaquetado, guías, CLAUDE.md y verificaciones ligadas al nombre antiguo. Confirmar con cargo tree --workspace --all-targets y búsqueda de referencias que no quedan dependencias ni rutas ejecutables, preservando el historial de decisiones. Construir de nuevo escritorio, CLI y runner. Conservar paquete estable anterior y procedimiento de recuperación. Si un consumidor sigue dependiendo de GPUI, no ejecutar M6.
