# Fable Studio · referencias y decisiones

Acompaña a fable-studio.html (prototipo retirado), una propuesta propia de Krad Desktop hecha desde cero. No reutiliza composición, colores, DOM ni CSS de `concepts.html`, `fable.html`, `opus.html` o `studies.html`. Lo único tomado de `concepts.html` es el catálogo de iconos de Rune (37 iconos de `rune-theme-opencode`, ver [ICON-LICENSE.txt](ICON-LICENSE.txt)), copiado tal cual con sus `viewBox`.

## Cómo abrirlo

Abrir el archivo en un navegador Chromium reciente con la ventana a 1440 × 900 o 1280 × 800. No carga nada de red. El estado vive en memoria hasta recargar. No hay procesos, modelos, git ni escritura en disco.

## Referencias inspeccionadas

Descargué y miré estas capturas oficiales el 18 de diciembre de 2026. Todas son imágenes públicas de la web o del repositorio de cada producto.

| Producto | Captura vista | Qué se ve | Qué tomé | Qué descarté |
|---|---|---|---|---|
| Conductor | https://www.conductor.build/conductor-app-hero-dark.webp | Tres columnas. Lista de workspaces, chat con burbujas del usuario a la derecha, «17 tool calls, 3 messages» plegado, fichas de archivos cambiados al final del turno, marcas finas en el borde derecho del chat, columna derecha partida en Changes y Run/Terminal, estado del PR arriba a la derecha. | Las marcas del borde como índice de prompts (aquí una marca por prompt, con salto). La idea de que la evidencia del turno sea compacta y abra el diff. El resumen `+43 −4` en la cabecera de la sesión. | Burbujas alineadas a la derecha. Fichas con borde por cada archivo. La columna derecha partida en dos alturas fijas. |
| Orca | https://raw.githubusercontent.com/stablyai/orca/HEAD/docs/assets/readme-hero.jpg | Barra lateral por host, repositorio y worktree con los agentes anidados, su modelo y su tiempo. Tarjetas «Started worker» y «Update from worker» en el chat del coordinador. Medidores de uso por proveedor en la barra de estado. Modo de permisos dentro del compositor. | Workers anidados bajo su lead con un codo. El informe del worker dentro del chat del lead. Medidores de uso del plan en la barra inferior. Modo de permiso junto al modelo. | Tarjetas redondeadas con hora para cada evento de worker. Filas de dos y tres líneas para todas las sesiones. Dos chats en paralelo como vista por defecto. |
| OpenCode Rune | https://raw.githubusercontent.com/anomalyco/opencode-rune/015fd9139798e77a7f8a1de9cf5e7d4be256acb8/docs/assets/app-hero-light.png | Sesiones como pestañas horizontales con inicial y punto de no leído. Conversación estrecha a la izquierda y resultado ancho a la derecha. Diff lado a lado con «2 unmodified lines». | Leer la conversación junto a su resultado. El punto azul de no leído. La cabecera de hunk como fila discreta. | La tira horizontal de sesiones, que no escala a 20 sesiones en 3 grupos ni muestra el grupo. Los paneles flotantes con esquinas grandes. |
| Zed | https://raw.githubusercontent.com/zed-industries/zed/HEAD/assets/readme/screenshot.png | Editor denso, bordes de un píxel, sin tarjetas, terminal en el pie, barra de estado con iconos pequeños, árbol de archivos con guías. | La densidad y la ausencia de contenedores del modo Editor. El terminal en el pie a todo el ancho. Migas de ruta sobre el archivo. | La barra de estado llena de iconos sin texto. |
| Vibe Kanban | https://raw.githubusercontent.com/BloopAI/vibe-kanban/HEAD/packages/public/vibe-kanban-screenshot-workspace.png | Chat con ancho de lectura en el centro, diff muy grande al lado, acordeón Changes/Git/Terminal/Notes en el extremo derecho. | La columna de prosa con ancho de lectura limitado. | Cuatro columnas a la vez. El diff con fondos verdes saturados a toda la fila. |
| Emdash | https://emdash.com/media/blog/public-v1-beta/v1beta.jpg | Lista con nombre de rama, `+47 −1`, icono de estado del PR y antigüedad en una sola línea. Rótulos de sección en mono y mayúsculas. | Una línea por sesión con metadatos alineados a la derecha. | Los rótulos en mono y mayúsculas. Las ramas como título de la fila. En Krad el título es la tarea. |
| Superset | https://raw.githubusercontent.com/superset-sh/superset/HEAD/apps/marketing/public/images/readme/diff-viewer.png | Comentario sobre una línea del diff con «Ask Claude Code · Reply · Resolve». | Comentar una línea del diff y que el comentario vaya al agente. Aquí va al borrador, nunca se envía solo. | La caja redondeada del comentario dentro del diff. |
| T3 Code | https://raw.githubusercontent.com/pingdotgg/t3code/HEAD/.github/readme/hero.webp | Filas de sesión con proyecto y rama. En la vista móvil, la aprobación sustituye al compositor con «Allow once / Allow session / Decline» y el campo dice «Send a message to decline and…». | Que escribir durante una petición sea siempre una respuesta que deniega. Que la aprobación viva donde estaba el compositor, como pide `CONTEXT.md` para un Ask. | Los tres botones apilados a todo el ancho con el primario relleno. La palabra «Approval» en ámbar como único indicador en la lista. |

También consulté, solo como contexto y a través de los resúmenes del buscador, https://www.warp.dev/articles/what-is-an-agentic-development-environment y https://thenewstack.io/a-hands-on-review-of-conductor-an-ai-parallel-runner-app/. No vi capturas de Warp, Cursor ni la app de Codex, así que no tomo nada visual de ellos.

## Lo que decidí por mi cuenta

**Personalidad: una mesa de corrección.** Papel frío, tinta, lápiz azul y rotulador amarillo. El color solo aparece donde significa algo. El azul es foco, enlace y selección activa. El amarillo de rotulador marca lo que espera al usuario y nada más. Verde y rojo quedan para diffs y resultados. Los temas se llaman Proof Light y Proof Dark.

**El chat es un documento, no un hilo de burbujas.** Cada prompt del usuario es un titular en la tipografía de interfaz, con su hora en el margen izquierdo. La respuesta del agente es prosa en serif (Charter y alternativas del sistema) con ancho de lectura. Las herramientas no interrumpen la prosa: van como notas al margen derecho, alineadas con el párrafo que las produjo, y cada nota abre su diff, su terminal o su worker. Cuando el chat mide menos de 730 px (1280 × 800 con el panel lateral, o el chat del modo Editor) las notas pasan a una línea bajo el párrafo. Settings permite cambiar la prosa a sans.

**Estados por forma y por marca, no por insignia.** En la lista: cursor que parpadea para trabajando, título subrayado con rotulador y rombo para esperando, punto azul y negrita para terminado sin leer, aspa roja para error, pequeño aro para inactivo, lápiz azul para borrador sin enviar. Las que esperan y las que fallan añaden una segunda línea con el motivo. Un grupo plegado conserva «1 waiting».

**Permisos sin tarjeta.** La petición ocupa el lugar del compositor, sobre la misma superficie y sin contenedor. No hay franja lateral, icono de alerta, caja para el comando ni botón blanco. La señal es una regla horizontal que se dibuja de izquierda a derecha y la palabra «Permission» marcada con rotulador. El comando es una línea mono con el `$` colgado en el margen, seguida de carpeta, alcance y reglas guardadas. Las respuestas son texto en línea con su atajo, y solo «Allow once» lleva el relleno amarillo, a 28 px de alto.

Reglas contra la aprobación accidental, todas activas en la demo:

1. Durante los primeros 600 ms tras aparecer (350 ms al entrar en una sesión que ya esperaba) las respuestas están atenuadas y no aceptan teclas ni clics.
2. Enter solo nunca aprueba. Aprobar exige `⌘↵`, o `⌥⌘↵` para la regla de sesión. Denegar es `⌘⌫`. Enter sin texto solo hace vibrar el aviso «Enter alone never allows».
3. El foco pasa a la petición, no a un campo. Una letra tecleada después del armado lleva al campo de respuesta, y enviar esa respuesta siempre deniega.
4. El borrador que se estaba escribiendo se guarda, se anuncia con «Your draft is kept» y vuelve al compositor con «Draft restored» al responder.
5. La respuesta queda escrita en el chat («You allowed this once · 14:07») y en el historial del Inbox.

Las preguntas usan la misma pieza: opciones numeradas, flechas para elegir, `⌘↵` para enviar o texto propio.

**Arquitectura.** Barra de ventana con entorno, modo de trabajo (ADE o Editor) y las vistas de ADE (Sessions, Notes, Review) como texto con subrayado deslizante. Búsqueda centrada. A la derecha, el contador de esperas que salta a la siguiente (`⌘J`). Tres columnas redimensionables y panel de utilidades en el pie a todo el ancho del área de trabajo. El modo Editor reutiliza la misma rejilla: árbol a la izquierda, archivos en el centro y el mismo chat a la derecha, sin perder sesión ni borrador. El Inbox es un panel que entra desde la derecha y solo navega. No responde permisos desde la lista.

**Movimiento.** Tres duraciones (120, 200 y 320 ms) y una sola curva de salida. Los paneles animan el ancho de la rejilla. La selección de la lista es una placa que se desliza. Los indicadores de modo y vista se desplazan. Cambiar de vista, modo o tema usa una transición de vista de 260 ms. El diff entra desde la derecha sobre la lista de cambios. La prosa del agente se escribe por palabras con cursor. Con `prefers-reduced-motion` o con el interruptor de Settings todo cambia de estado al instante y la prosa llega entera.

**Detalles propios de Krad.** Dos grupos `krad-ade` en hosts distintos, uno con su etiqueta `build-box`. Sesión en cloud runner. Caída del host con «Reconnect». Problem lens en el editor. `krad list` en el terminal simulado. Cola de mensajes mientras el agente trabaja. «Allow cargo test * this session» se recuerda y el siguiente turno lo aplica sin preguntar.

## Recorrido de prueba

1. Con la sesión inicial pulsar Enter, escribir una frase y borrarla. Nada se aprueba. `⌘↵` aprueba y el contador baja.
2. Settings → Raise now sobre «Palette CSS custom properties» mientras se sigue escribiendo. El borrador se conserva.
3. Abrir `reattach.rs` desde una nota al margen, comentar la línea 47, moverse con `[` y `]`, volver con Esc.
4. `⌘E` para Editor, editar, `⌘S`. `⌘K`, Inbox, Notes, Review → Fix with agent, Zen con `⌘⇧F`, tema oscuro.

## Qué verifiqué y qué no

Verificado con Chromium sin cabecera a 1440 × 900 y 1280 × 800, sin errores de consola: el recorrido anterior, cola de mensajes, regla de sesión, denegar con respuesta, pregunta con opciones, plegado de grupos, redimensionado, reconexión del host, terminal y movimiento reducido. Medí a mitad de transición que la rejilla interpola el ancho. Contraste calculado: texto terciario 4,8:1 sobre el fondo claro y 5,8:1 sobre el oscuro, tinta sobre rotulador 12:1 o más.

No verificado: Safari y Firefox, escalas 150 y 200 %, lector de pantalla, y la fluidez real de las animaciones, que solo comprobé por estados inicial, intermedio y final.

Limitaciones de la demo:

- La serif depende del sistema. En macOS es Charter. En Windows y Linux cae a Sitka, Cambria o Georgia.
- En un navegador con cromo propio `⌘N`, `⌘J` o `⌘,` pueden quedarse en el navegador. La paleta ofrece las mismas acciones.
- El editor es un área de texto con resaltado superpuesto. No tiene undo propio, completado ni dos paneles.
- Quedan fuera Kraddies, automatizaciones, variantes, Archive, búsqueda dentro del chat, adjuntos, commit, discard y merge. Settings solo tiene Appearance. Los botones afectados lo dicen al pulsarlos.
- Los valores de color, tamaño y tiempo son de estudio. No cambian `krad-palette` ni los temas instalados.
