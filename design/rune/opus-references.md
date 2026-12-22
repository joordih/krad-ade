# Krad Studio · referencias y decisiones

Diseño propio desde cero para opus-studio.html (prototipo retirado). HTML autónomo y sin red. Datos simulados en memoria. Textos de interfaz en inglés. Revisado el 18 de diciembre de 2026.

## Método

1. Busqué en la web ADEs y herramientas de agentes con capturas oficiales. Descargué las imágenes a una carpeta temporal fuera del repositorio y las inspeccioné una por una.
2. Anoté qué resolvía bien cada una y qué no encajaba con CONTEXT.md (Session, Group, Ask, Work mode, Side panel, Utilities panel, Archive, Worktree).
3. No abrí la composición, el DOM ni el CSS de `concepts.html`, `fable.html`, `opus.html` ni `studies.html`. Solo copié del primero el objeto `icons`, que contiene el catálogo SVG de Rune (licencia en [ICON-LICENSE.txt](ICON-LICENSE.txt)). Comprobé sus tokens solo para no repetirlos: marfil, verde petróleo y paneles flotantes de radio 12.

## Referencias inspeccionadas

### 1. Conductor (Mac, varios Claude Code y Codex en worktrees)

- Página: https://www.conductor.build/
- Captura analizada: https://www.conductor.build/conductor-app-hero-light.webp (también la [versión oscura](https://www.conductor.build/conductor-app-hero-dark.webp))
- Documentación: https://docs.conductor.build/

**Lo que vi.** Tres columnas. A la izquierda, espacios de trabajo con edad relativa (10h, 1d) y avatares. En el centro, la conversación con las llamadas a herramientas plegadas en una línea ("17 tool calls, 3 messages") y los archivos tocados como chips con +/−. A la derecha, el panel Changes con la ruta truncada por la izquierda y los contadores, Checks, Review y un "Ready to merge" con el botón Merge. Debajo, Run y Terminal.

**Lo que tomé.** La relación conversación ↔ cambios en paralelo: el panel lateral siempre muestra qué tocó el agente. La ruta truncada por el principio para que se vea el nombre del archivo. La edad relativa en cada fila.

**Lo que descarté.** La lista plana de workspaces sin grupos ni host. Krad necesita Group, Worktree, host SSH y cloud runner, y tiene homónimos entre hosts. También descarté los chips de archivo debajo del turno, que duplican el panel de cambios.

### 2. Warp 2.0 (Agent Management Panel y permisos)

- Artículo: https://www.warp.dev/blog/reimagining-coding-agentic-development-environment
- Capturas analizadas: [panel de agentes](https://b0olj48ynho64j26.public.blob.vercel-storage.com/agent_mgmt_4_07fe813a90.png), [permisos](https://b0olj48ynho64j26.public.blob.vercel-storage.com/permissions_3_024e0a84a3.jpg), [diff](https://b0olj48ynho64j26.public.blob.vercel-storage.com/code_diff_3_8aa4b4d548.jpg)
- Documentación: https://docs.warp.dev/agent-platform/local-agents/overview

**Lo que vi.** Un panel "Agents" con cada tarea, un glifo de estado de forma distinta (triángulo, círculo, check, cuadrado) y una frase sobre lo que necesita ("Requires your approval of generated code diff"). Los permisos se configuran por categoría (Apply diffs, Read files, Create plans, Execute) con Always allow, Always ask y Agent decides, además de allowlist y denylist de comandos.

**Lo que tomé.** Estados que se distinguen por su forma y no solo por el color. Lo aplico en todas las filas: rombo relleno para quien espera, arco que gira para quien trabaja, check, aro, aspa y aro discontinuo cuando el host está desconectado. De Warp también viene la idea de que una petición diga qué regla aplica. Mi permiso muestra la fila "Rule: No allow rule matches".

**Lo que descarté.** El panel flotante con vidrio sobre una imagen de fondo y las tarjetas apiladas. Es la estética que el usuario rechaza.

### 3. Zed (panel de agente, revisión y permisos de herramientas)

- Página: https://zed.dev/agentic (captura [review-poster](https://zed.dev/cdn-cgi/image/width=2048,quality=75,format=auto/img/agentic/posters/review-poster.webp))
- Permisos: https://zed.dev/docs/ai/tool-permissions

**Lo que vi.** El diff ocupa el editor y lleva Reject y Keep por bloque, con atajos visibles (⌘N, ⌘Y, ⌘⇧N…). La conversación queda a la derecha. El compositor indica modo (Write) y modelo. Según la documentación, el permiso ofrece Allow once, Deny once y "Always for <tool/pattern>".

**Lo que tomé.** Acciones por bloque en el diff: mi "Revert hunk" pide confirmación con un segundo clic y ofrece Undo. Los atajos se muestran junto a cada acción. Las tres opciones de alcance del permiso (una vez, esta sesión, denegar) usan verbos concretos. Editor mode con el chat en el Side panel, que coincide con la definición de CONTEXT.md.

**Lo que descarté.** Atajos de un solo modificador sin protección temporal. Para aprobar comandos con efectos prefiero un modificador obligatorio más un retardo de armado.

### 4. OpenCode Rune (referencia citada en README.md)

- Captura: https://github.com/anomalyco/opencode-rune/blob/015fd9139798e77a7f8a1de9cf5e7d4be256acb8/docs/assets/app-hero-light.png

**Lo que vi.** Sesiones como pestañas superiores con letra de harness. La conversación a la izquierda incluye un bloque de Checks con estados, y a la derecha está "Files Changed" con árbol y un diff lado a lado.

**Lo que tomé.** Leer la conversación junto a su resultado: la lista de archivos y el diff del archivo seleccionado aparecen a la vez en el Side panel, sin navegar a otra pantalla. El checklist es compacto y queda encima del compositor.

**Lo que descarté.** Las sesiones en pestañas horizontales. Con 10 sesiones en 3 grupos y homónimos, el índice agrupado y permanente es más claro (hipótesis A de views.md).

### 5. Google Antigravity (Agent Manager)

- Página y captura: https://antigravity.google ([new-chat](https://antigravity.google/assets/image/product/new-chat.png?v=19bfd893))
- Descripción de la bandeja (solo texto): https://www.testingcatalog.com/google-prepares-new-inbox-mode-for-antigravity-sidebar/ y https://codelabs.developers.google.com/getting-started-google-antigravity

**Lo que vi.** El compositor indica dónde se ejecutará el trabajo: Local o New Worktree, y la rama. Según los textos, la bandeja separa Inbox y Resolved, muestra estados como Blocked o Idle y tiene un estado "All caught up".

**Lo que tomé.** Una bandeja con dos secciones, "Needs you" y "Earlier", y estado vacío. El destino (grupo, host, rama) siempre visible en la cabecera de la sesión.

**Lo que decidí distinto.** No se puede aprobar desde la bandeja. Solo abre la sesión con el foco en la petición, junto a lo que hizo el agente. Así se evita aprobar fuera de contexto.

### 6. Codex app (OpenAI)

- Documentación: https://developers.openai.com/codex/app y https://developers.openai.com/codex/app/worktrees
- Captura analizada: https://developers.openai.com/images/codex/video-posters/proactive-teammate-v2.webp

**Lo que vi.** El compositor incluye el modo de acceso ("Full access") con un color de aviso, además del modelo, el esfuerzo y el micrófono.

**Lo que tomé.** El modo de permisos es un chip del compositor que siempre se ve. En mi diseño "auto" se pinta en rojo porque ejecuta sin preguntar. El nombre es el de CONTEXT.md: Permission mode.

## Mezcla crítica

| Necesidad de Krad | Fuente | Decisión |
|---|---|---|
| Ver quién espera sin salir de la tarea | Warp (forma de estado), Antigravity (inbox) | Contador global en la barra superior y salto con ⌘J. Bandeja con ⌘I. Rombo de espera en la fila. Seguir viendo quién espera en Zen. |
| Conversación junto a sus cambios | Conductor, OpenCode Rune | Side panel con la lista de archivos y el diff del archivo activo a la vez. Ensanchar con un clic. |
| Revisar por bloques | Zed | Revert hunk en dos pasos con Undo. En Review, la casilla Viewed pliega el archivo. |
| Destino explícito | Antigravity, Conductor | La cabecera de la sesión muestra grupo, host (This Mac, build-box o atlas) y rama. Los grupos llevan un chip de host. |
| Permisos legibles | Zed (alcances), Warp (reglas) | La petición muestra la acción en una frase, el comando como texto, y Where, Writes, Network y Rule. |
| Modo de permisos | Codex | Chip en el compositor y en la barra de estado. |

## Decisiones propias

**Arquitectura visual: "libro mayor" (ledger).** La conversación es un registro con una columna de horas monoespaciada a la izquierda y el contenido a la derecha. No hay burbujas ni tarjetas por mensaje. Las herramientas ocupan una línea mono: verbo, argumento y resultado alineado a la derecha, con el diff en barras de cinco celdas. Los hitos (permiso concedido, worker iniciado, harness caído) son líneas con una regla fina que cruza la columna. Los paneles quedan a ras, separados por líneas de 1 px y sin sombras. Solo flotan los elementos superpuestos: paleta, bandeja, ajustes y menús.

**Distribución.** Barra de título de 40 px con entorno, Work mode (ADE | Editor), las vistas Sessions, Notes y Review, el contador de esperas, la búsqueda, la bandeja, el tema y los ajustes. Debajo hay tres columnas redimensionables: navegación (276 px), escenario y Side panel (420 px). A 1280 bajan a 252 y 356, y la búsqueda se reduce a icono. El Utilities panel queda abajo y la barra de estado mide 24 px. En Editor mode la columna izquierda pasa a ser el File tree, el centro muestra las pestañas de archivo y el Side panel contiene el chat de la sesión con su propio borrador. El terminal se abre en Utilities.

**Tipografía.** La de sistema (SF Pro o Segoe UI Variable) para la interfaz a 13/18, con una mono de sistema (SF Mono, Cascadia o JetBrains Mono si está instalada) para código, horas y comandos. Las notas en modo lectura usan la serif de sistema (New York, Charter o Georgia) a 16/27, para que leer una nota se distinga de trabajar. Las etiquetas de sección van en versalitas con tracking (10,5 px, 0,08 em).

**Paletas.** Claro "porcelana": fondo #E9ECF0, paneles #F4F6F8, escenario blanco y tinta #14171C. Oscuro "carbón": #0B0C0F, #111318, escenario #15171C y tinta #E8EAEE. El acento es cobalto (#2C46D6 / #8C9EFF), con moss y plum como alternativas en Settings. El ámbar solo marca a quien espera, en el rombo, la etiqueta y el contador, nunca como franja o fondo. Los textos secundarios están ajustados para 4,5:1 sobre el fondo en que aparecen. Es un objetivo, no una medición instrumental.

**Personalidad.** Un instrumento de precisión, sobrio y tipográfico. Se apoya en la columna de horas, las barras de diff, los glifos de estado con forma propia y una marca K dibujada a mano. Evito gradientes, vidrio, iconos dentro de círculos de color y botones blancos grandes.

### Interacción de permisos (sustituye al patrón rechazado)

Según CONTEXT.md, una Ask ocupa el lugar del compositor. El diseño:

- **Sin tarjeta.** La petición es el propio pie del escenario y se separa de la conversación con una línea de tinta de 1 px. No lleva franja lateral, contenedor redondeado, icono de alerta ni fondo ámbar.
- **Lectura en cuatro líneas.** Primero la clase (PERMISSION, QUESTION o PLAN APPROVAL) en versalitas ámbar, con harness, modelo, modo y un contador "waiting 0:42". Después, la acción en una frase. Luego el comando como texto mono coloreado por tokens (programa en negrita, flags atenuados, paquete en acento), con la etiqueta RUN en la columna de horas y no dentro de otra caja. Por último, el alcance: Where, Writes, Network y Rule.
- **Decisiones.** Botones de 30 px con radio de 4 y borde fino: Deny ⌥D, Allow this session ⌥S y Allow once ⌥A. Solo Allow once lleva el acento, con un fondo tenue. "Reply instead" es un botón de texto que abre una línea para escribir. Cmd+Enter envía y deniega con una nota.
- **No se aprueba por accidente al escribir.**
  1. Las teclas sueltas y Enter nunca responden. Si alguien teclea con la petición enfocada, aparece el aviso "Typing doesn't answer…" con una pequeña sacudida, y no pasa nada más.
  2. Responder exige un clic o Alt/⌥ con una letra (se lee `event.code`, así funciona en cualquier distribución de teclado).
  3. **Retardo de armado.** Durante 650 ms tras aparecer la petición, o al volver a ella desde otra sesión o desde la bandeja, los botones están atenuados y una línea fina se dibuja de izquierda a derecha bajo ellos. Un ⌥A pulsado antes no hace nada y lo explica.
  4. El foco va a la región de la petición y nunca a un botón de aprobar.
  5. El borrador se conserva ("Draft kept · …") y vuelve al compositor al resolver.
- **Primera respuesta gana.** Con Simulate → "Another client answers the permission", la petición se convierte en "Allowed once answered first from Krad Web on iPad. Nothing was sent from here.". Se quitan las acciones obsoletas, baja el contador y el aviso se queda hasta que el usuario vuelve al compositor.
- **Pregunta y plan** siguen la misma gramática. Las opciones se eligen con un clic o ⌥1–⌥4 y se envían con "Send answer ⌥↵", que no se activa hasta elegir. El plan se aprueba con ⌥A o vuelve a planificación con una nota.

### Coreografía

- Escala de 120, 200 y 300 ms. Las entradas usan `cubic-bezier(.2,.8,.2,1)` y los paneles un muelle `cubic-bezier(.32,.72,0,1)`. Los desplazamientos son de 4 a 14 px.
- **Cambio de sesión.** El fondo de selección se desliza hasta la nueva fila. El escenario entra en cascada: cabecera, registro y pie, separados 30 ms y con 5 px de desplazamiento. El Side panel aparece con un fundido.
- **Cambio de vista.** Desliza en horizontal según el orden Sessions → Notes → Review. El subrayado de la pestaña viaja.
- **Cambio de Work mode.** El pulgar del segmento se desliza y las tres columnas entran escalonadas con una escala de 0,992.
- **Llega una petición.** La fila destella en ámbar una vez, el contador gira como un rodillo y aparece un toast con "Open". Nunca roba el foco.
- **Se resuelve.** La petición baja y se desvanece en 160 ms. El hito y la respuesta entran en el registro y el compositor sube con el borrador.
- **Paneles.** Las columnas se animan con `grid-template-columns`; el Utilities panel, con su altura. Al arrastrar los separadores la transición se desactiva.
- **Tema.** Un velo del color anterior se desvanece en 260 ms.
- **Movimiento reducido.** Settings → Motion (System, Full o Reduced) respeta `prefers-reduced-motion`. En modo reducido no hay animaciones y el estado se aplica al instante. El retardo de armado se mantiene porque es una medida de seguridad, no decoración.

## Funcionalidad cubierta en la demo

Sesiones agrupadas por Group con host y worktree, workers anidados, cloud session y homónimos ("Fix flaky reconnect" en This Mac y en build-box) · borradores por sesión que sobreviven a cambios de sesión, vista y Work mode · tres Asks (permiso, pregunta y plan) · checklist · Side panel con cambios y diff, Revert hunk con confirmación y Undo · Editor mode con File tree, pestañas, edición con resaltado, marca de sin guardar, ⌘S y aviso al cerrar · terminal simulado (`help`, `ls`, `git status`, `git diff --stat`, `cargo test`, `krad list`, historial con ↑↓) y pestaña Activity · Notes con lectura y edición, enlaces `[[…]]`, backlinks y nota nueva · Review con checks, Viewed, hilo con respuesta y resolución, Approve y Merge en dos pasos, Merge bloqueado por CI y Fix with agent (crea una sesión con borrador sin enviar) · bandeja · paleta ⌘K con sesiones, archivos, notas, comandos `>` y búsqueda en chats `#` · Zen (⌘.) con Esc y el contador de esperas siempre visible · temas claro, oscuro y sistema con tres acentos · simulaciones de respuesta remota, petición nueva y caída de host.

Atajos: ⌘K, ⌘J, ⌘I, ⌘E, ⌘1–3, ⌘., ⌘\\, ⌘\`, ⌘, y ⌘S. En Windows y Linux son Ctrl. Los atajos globales siempre llevan modificador, así que no interceptan teclas del terminal ni del editor.

## Verificación realizada

Probé con Chromium headless (playwright-core instalado en una carpeta temporal, fuera del repositorio) a 1440×900 y 1280×800, en claro y oscuro, sin errores de consola. Recorridos comprobados por script: ⌥A antes del armado no responde, teclear y Enter muestran el aviso, ⌥A armado concede y devuelve el foco al compositor, el borrador persiste al cambiar de sesión, ⌘J salta y enfoca la petición, la respuesta remota bloquea la acción local, ⌥1 y ⌥↵ responden la pregunta, la nota de plan vuelve a planificación, se puede editar y guardar en Editor y responder desde el Side panel, funcionan el plegado de grupos, Approve, Fix with agent y el terminal, y la caída de build-box cambia filas, chip, barra de estado y placeholder.

## Limitaciones

- No ejecuté ninguno de los productos de referencia. Me basé en capturas oficiales de marketing o documentación, que pueden estar idealizadas o desactualizadas.
- De Antigravity no encontré una captura de la bandeja; solo descripciones en texto. De Codex solo vi el compositor, no la vista de hilos ni su permiso. Del permiso de Zed leí la documentación pero no vi captura.
- La herramienta de vista previa del entorno no admite `file://`, así que la revisión visual se hizo con capturas headless, no en la ventana compartida con el usuario.
- El resaltado de sintaxis es aproximado (expresiones regulares). El editor es un `textarea` superpuesto, sin IME probado, LSP ni deshacer propio.
- El contraste se fijó con valores de diseño, sin medirlo con herramienta en cada fondo.
- No se probaron lector de pantalla, escalas del 150 o 200 % ni 800×600. El mínimo declarado es 960×560.
- Los datos, nombres de modelos, PR e hilos son ficticios.
