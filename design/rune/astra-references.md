# Krad Studio · Astra

Abrir el prototipo (prototipo retirado). Es un documento autónomo y sin red. La primera sesión muestra una restauración de paneles con un test pendiente. Los mensajes, el resultado del shell y los parches son ficticios. El editor permite probar escritura y conserva el borrador por archivo en memoria. El diff representa el turno original del agente, no se recalcula al editar. Recargar reinicia el estado.

## Referencias visuales consultadas

- [Conductor, captura oficial del escritorio](https://www.conductor.build/conductor-app-hero-dark.webp). La barra superior mantiene varias tareas abiertas y el navegador agrupa el trabajo. Separé las sesiones abiertas de las disponibles. Las primeras tienen pestañas, las segundas aparecen en Sessions por grupo. El punto ámbar tiene una sola función, localizar una respuesta pendiente.
- [Zed, captura de revisión](https://zed.dev/img/agentic/posters/review-poster.webp). El parche ocupa el espacio de edición y el agente sigue visible a la derecha. Mantengo el archivo al pasar de Diff a Editor y sitúo la terminal debajo del código para que su apertura no desplace el historial del agente.
- [OpenCode Rune, captura oficial](https://github.com/anomalyco/opencode-rune/blob/015fd9139798e77a7f8a1de9cf5e7d4be256acb8/docs/assets/app-hero-light.png). Me interesan el navegador de cambios angosto, los contadores junto al archivo y la separación por superficies. Aproveché los [iconos de Rune](ICON-LICENSE.txt). El chat muestra los mismos archivos que el árbol y abre el parche correspondiente.

## Decisiones propias

El escritorio abre directamente en un cambio de código. La persona puede leer lo que va a probar antes de conceder permiso. La última frase del turno pregunta por el test. El comando va debajo como texto seleccionable, junto al equipo y directorio. Las dos respuestas exigen activar el botón correspondiente. Ningún atajo global concede permisos.

El grafito oscuro y el blanco frío comparten acentos de tinta azul y la misma jerarquía. Los colores de sintaxis se ajustan por tema. La marca K y el indicador de pestaña hacen reconocible la ventana sin repetir el nombre del producto. El modo Zen amplía el mismo chat y Esc recupera el reparto anterior. El cambio de sesión mueve el contenido entrante y el indicador. La terminal redistribuye altura, los paneles redistribuyen anchura y el tema interpola las superficies. Las transiciones se desactivan con movimiento reducido.

## Recorrido corto

1. Cambiar a Sessions y elegir Retry policy. Escribir un borrador y regresar a Session restore.
2. Abrir state.rs desde el chat, marcarlo revisado y abrir Review changes. Volver a restore.rs y alternar Diff y Editor.
3. Probar Zen y Esc. Aceptar una ejecución ficticia y leer la salida. Abrir Inbox y rechazar la otra.
4. Usar Cmd/Ctrl K para buscar Session notes y Cmd/Ctrl J para mostrar la terminal. Escribir help. Cambiar el tema desde la esquina superior derecha.

## Segunda iteración

Abrir Studio II (prototipo retirado). Comparar con la primera versión en la misma ventana. Los dos HTML son autónomos y mantienen sus propios datos de ejemplo en memoria.

- [OpenCode Rune en escritorio](https://github.com/anomalyco/opencode-rune/blob/015fd9139798e77a7f8a1de9cf5e7d4be256acb8/docs/assets/app-hero-light.png) y su [vista de terminal](https://github.com/anomalyco/opencode-rune/blob/015fd9139798e77a7f8a1de9cf5e7d4be256acb8/docs/assets/showcase-terminal.png) inspiran la conversación a la izquierda del trabajo, el selector de archivos dentro del panel y la comparación entre revisiones. El terminal se despliega bajo el código para conservar la lectura del turno.
- [Code Editor UI Design de Piyush en Collect UI](https://collectui.com/designs/code-editor-ui-design-inspiration) muestra una columna de herramientas, navegación translúcida por secciones y un editor opaco. La demo simula ese fondo con color local y capas CSS. No lee el escritorio ni descarga fondos.
- [Captura de MonoCode](https://github.com/user-attachments/assets/89e04066-69de-473d-9aab-88b9ca3e3b7b) del [repositorio oficial](https://github.com/hardbeat920/monocode) inspira las pestañas de sesión con proveedor, la rama bajo el título y el resultado gráfico junto al archivo. El gráfico de restauración usa datos inventados para la demo. Las cifras no son mediciones de Krad.

La fila superior cambia de sesión. El lateral alterna entre sesiones agrupadas y cambios. El primer turno contiene un gráfico navegable con puntero o flechas. Arrastrar la separación vertical entre chat y código o enfocarla y usar las flechas. Un doble clic recupera el reparto inicial. Desde el editor elegir Diff y Split. La vista del parche sigue representando los cambios del turno aunque se edite un borrador local.

La petición reemplaza al compositor para mantener las acciones visibles. Write instead recupera la escritura. Enviar esa respuesta deniega el comando, y Permission vuelve a la petición sin borrar el texto. Allow once muestra una salida simulada. Solo los botones de respuesta conceden o rechazan permisos de manera directa. El modo Zen se cierra con Escape. El selector de apariencia está en la barra izquierda.
