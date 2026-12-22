# Krad Desktop en Rune · reproducción 1:1 de v2

**Alcance de la primera entrega.** Kraddies y Automations (V09, T13 y T14) quedan aplazados por decisión del usuario. La galería conserva las dos escenas de desarrollo. Las nueve escenas restantes entran en la aceptación visual de esta entrega. De los 56 comandos de GPUI, 53 siguen en alcance y tres deben permanecer ocultos en Rune.

La referencia vinculante son los once lienzos de la página v2 de [redesign](../redesign/README.md), identificados en [canvas.json](../redesign/canvas.json). Implementar cada vista, estado y transición con componentes nativos de Rune. Los HTML sirven para medir y comparar. Quedan fuera del ejecutable tanto React como el navegador, las capturas usadas como interfaz y la v1 descartada.

La elección visual está cerrada. Esta secuencia sustituye la exploración H1–H2 y la elección de motor del [plan anterior](../README.md). GPUI sigue disponible para comparar comportamiento y volver atrás durante la migración. Las once vistas tienen una primera implementación nativa con datos de ejemplo. Véanse la [guía de ejecución](../../../crates/krad-rune/README.md), el [registro de comprobaciones](verification.md) y las [tareas pendientes](todo.md). La aceptación visual y la integración con el runtime siguen abiertas.

## Inicio y navegación

El arranque normal abre Home en Sessions con el espacio activo de Krad. La barra conserva los botones de macOS, menú, vista general, búsqueda, Sessions, Notes, Review, selector de entorno y atención. El selector cambia el entorno sin mezclar proyectos, notas ni paneles. La selección de un proyecto filtra sus sesiones y la cuadrícula vuelve al conjunto del entorno.

La galería con datos reproducibles se abre explícitamente con `--scene`. Home lee el perfil guardado e intenta adquirir su bloqueo exclusivo. Si está ocupado, conserva la navegación en lectura y permite reintentar con ⌘R. Con el bloqueo, Rune recibe instantáneas y eventos de `krad-client` para los chats locales. El atajo ⌘N crea una sesión temporal al enviar el primer mensaje. Notes y Editor guardan archivos locales mediante el protocolo de archivos del runtime. La siguiente fase debe conservar los identificadores nuevos al reiniciar, verificar el envío con proveedores y extender la conexión a las demás vistas sin perder pestañas, ajustes ni historial. Las acciones sin conexión permanecen fuera del recorrido de uso real.

## Cómo demostrar el 1:1

1. Reproducir cada lienzo a 1440 × 900 puntos lógicos. Fijar plataforma, escala, fuentes cargadas, textos, datos, reloj, cursor y selección. Capturar el estado inicial y cada estado del [recorrido](todo.md). Registrar el archivo de origen y su hash para poder repetir la comparación.
2. Medir por vista cajas, alineación, espaciado, radios, líneas base, saltos de línea, colores, iconos, sombras, recortes y orden de capas. Por ejemplo, Session usa fondo `#080808`, superficies `#161616` de radio 10, separación 8, barra superior 44, lateral abierto 240 y panel derecho 600. Usar Inter e IBM Plex Mono con los pesos del original. Extraer valores de cada lienzo antes de compartir estilos.
3. Renderizar en Rune con los mismos datos. Comparar por superposición y diferencia de píxeles a escala idéntica. Exigir cero desplazamientos y cero diferencias sin explicar. Aislar variaciones de rasterización de glifos por plataforma con recortes y métricas. Una fuente ausente, un icono aproximado o un salto de línea distinto bloquean la vista. No aplicar una tolerancia global.
4. Muestrear transiciones con reloj controlado al inicio, en puntos intermedios, en el máximo rebote y al estabilizar. Medir también cierre, interrupción e inversión. La duración del muelle y su tiempo de estabilización son distintos. Ante discrepancias prevalece el comportamiento observable del lienzo concreto para ese estado. Registrar la diferencia frente a Motion.
5. Conservar por estado la pareja de capturas, la diferencia, la secuencia de entradas y el resultado funcional. Repetir al cambiar componentes compartidos. Probar aparte escalado, ventanas estrechas, textos largos, tema claro y accesibilidad. Documentar como extensión cualquier estado sin referencia visual.

## Secuencia de integración

| Fase | Entrega | Condición para avanzar |
|---|---|---|
| A · T01–T03 | Referencias, viabilidad nativa y Motion | Reproducir el banco de movimiento y verificar fuentes, entrada y renderizado en Rune. |
| B · T04–T08 | Sesión completa | Crear un chat, delegar, resolver una petición y revisar cambios sin perder el borrador ni el terminal. Comparar el recorrido completo antes de extender los controles compartidos. |
| C · T09–T15 | Vistas especializadas | Validar cada lienzo por separado con datos repetibles y después con el runtime. Editor depende del trabajo de terminal. Variants reutiliza el diff y Automations la selección de Kraddie. |
| D · T16–T17 | Paridad y distribución | Cerrar las lagunas funcionales y ensayar la vuelta a GPUI antes de distribuir. La retirada de GPUI queda en otra decisión. |

## Límites técnicos

- En R0 identificar la revisión de Rune, dependencias, destino de compilación y permisos pendientes según CLAUDE.md. Verificar los riesgos R1–R4 de [ejecución](../execution.md) antes de integrar cada área. Un bloqueo técnico se documenta sin degradar el diseño.
- Mantener los componentes y el estado de presentación en el cliente Rune. Usar `krad-client` para snapshots, eventos y comandos. Conservar la identidad de runtime, entorno y sesión al cambiar de contexto. El runtime mantiene la autoridad sobre respuestas, operaciones y persistencia. El editor conserva sus búferes locales.
- Para cada entrega separar la reproducción con datos de prueba de la conexión real. Una animación de éxito solo se muestra tras confirmación. Si una acción del diseño carece de soporte, registrar el contrato pendiente y bloquear su aceptación. Esto afecta especialmente a Undo tras elegir una variante.
- Cruzar [V01–V12](../views.md) y [commands.csv](../commands.csv) con las tareas. Mantener funciones sin lienzo propio, incluidos hosts remotos, extensiones y recuperación de errores. Resolver los estados que necesiten diseño adicional por separado, sin alterar los once originales.
