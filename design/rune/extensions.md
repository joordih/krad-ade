# Extensiones en Rune: draft del port

Estado: F0 a F5 hechas y probadas en la app; desde F3, con Docker y un perfil aparte. Quedan las dos decisiones de Jordi. Es la parte de extensiones de la fila V12 de [views.md](views.md).

## Resumen

El motor de extensiones ya está en este repo. Lo que se perdió es la capa de la ventana: vivía en `krad-ui` (GPUI) y se borró en `a449c10c` ("Remove the GPUI interface") sin equivalente en `krad-rune`.

Hoy funcionan las extensiones con solo manifiestos (lenguajes, servidores, toolchains) y los programas que usan comandos, botones, avisos, eventos, vistas, menús, preguntas, terminales, herramientas para agentes y contenedores como entorno.

No hace falta traer nada de `krad-ade`: su `main` (`ec3e5fc8`) es ancestro de este repo. El código antiguo se lee con `git show ec3e5fc8:crates/krad-ui/src/environment_shell/extensions/…`.

## Qué hay y qué falta

| Pieza | Estado | Dónde |
|---|---|---|
| Protocolo, manifiesto, modelo de vistas (API 1.3) | Hecho. La 1.3 añade `wsl` a `HostInfo` | `krad-extension-api`, `krad-extension-id` |
| Instalar, actualizar, quitar, índice, confianza por huella | Hecho | `krad-extensions` |
| Arranque del programa, JSON-RPC, permisos, reinicios, log | Hecho. Un programa que deja de leer ya no bloquea la ventana | `krad-extensions/src/program` |
| Ajustes y secretos de extensiones | Hecho | `krad-store` |
| SDK de Rust y TypeScript, esquema | Hecho | `sdk/` |
| Settings › Extensions: índice, git, carpeta, confianza, actualizar, quitar, ajustes y secretos | Hecho en F0 | `krad-rune/src/features/settings/extensions/` |
| Estado y log del programa en Settings | Hecho en F1 | `krad-rune/src/features/settings/extensions/program.rs` |
| Ciclo de vida de los programas | Hecho en F1 | `krad-rune/src/runtime/extensions/` |
| Comandos en la paleta y botones de la barra de título | Hecho en F1 | `krad-rune/src/shell/extensions.rs` |
| Popovers y atajos | Hecho en F2 | `krad-rune/src/shell/extensions/{popover,keys}.rs` |
| Menús contextuales | Hecho en F3: ficheros, carpetas, pestañas y proyectos | `krad-rune/src/{runtime,shell}/extensions/menus.rs` |
| Dibujo de vistas | Hecho en F2 y F3, menos `Terminal` | `krad-rune/src/features/extension_view/` |
| Zonas fuera del popover | Hecho en F3 | `runtime/extensions/views/zones.rs`, `shell/extensions/page.rs` |
| Toasts y progreso | Hecho en F1 | `krad-rune/src/shell/extensions/toasts.rs` |
| Terminales y preguntas | Hecho en F3 | `runtime/extensions/{terminals,questions}.rs`, `runtime/bridge/workspace/extension_terminals.rs` |
| Eventos de la app hacia los programas | Hecho en F1 | `krad-rune/src/runtime/extensions/events.rs` |
| Herramientas para agentes | Hecho en F4 | `runtime/extensions/tools.rs`, `runtime/connection/delegations.rs` |
| Host kinds (contenedores) | Hecho en F5 | `runtime/extensions/machines.rs`, `runtime/bridge/workspace/machines.rs`, `shell/dialogs/workspace/machines.rs` |

El código antiguo son 11.459 líneas en 49 ficheros, tests incluidos. No se copia: el estado se reescribe sin tipos de UI y el dibujo se hace con `El`.

## Dónde va cada cosa

`CLAUDE.md` dice que las extensiones viven con la ventana. Se respeta.

- `krad-rune/src/runtime/extensions/`: el host. Registros, slots, ciclo de vida, llamadas, catálogo de herramientas, máquinas. Sin tipos de `rune`, para poder probarlo sin ventana y moverlo al runtime si un día hace falta.
- `krad-rune/src/features/extension_view/`: de `Node` y `Patch` a `El`.
- `krad-rune/src/shell/extensions/`: paleta, barra de título, zonas, atajos.
- `features/settings/extensions/`: la página, partida por instalar, explorar y valores.

Los programas y git corren en hilos propios y despiertan la ventana con el `Waker` del bridge, como hace `features/editor/lsp/server.rs`.

## Fases

Cada fase termina con una extensión real del índice funcionando.

### F0. Instalar y configurar (hecha)

- Añadir desde una dirección git y desde el índice (`joordih/krad-extensions-index`), con búsqueda y compatibilidad de API.
- Actualizar, con nueva confianza si cambia la huella. Quitar, que hoy no se puede.
- Ajustes declarados (texto, número, toggle, opciones) y secretos.
- `krad-store`: los ajustes reciben la carpeta del perfil abierto y los secretos son métodos de `Secrets`, así los tests no tocan el llavero.

**Hecho cuando** se instala Spotify desde el índice, se cambia un ajuste, se reinicia Krad y sigue ahí, y al quitarla desaparece su clon.

Comprobado en macOS: un test recorre clonar, configurar y quitar sobre `rune::Runtime`, las tres extensiones del índice se instalan y se quitan por red, y la escena `settings-extensions` dibuja la lista. Probada a mano en la app.

### F1. Programas, comandos y eventos: Discord RPC (hecha)

- Slots por extensión y entorno: arranque perezoso, activación `startup`, cola de lo pendiente, reinicios, fallo visible con reintento, instalación del runtime que falte.
- Parar el programa al desactivar, quitar, cambiar la huella o cerrar la ventana.
- Llamadas básicas: `WorkspaceContext`, ajustes, secretos, toasts, abrir fichero, ejecutar comando, suscripción a eventos.
- Eventos de espacio de trabajo (entornos, grupos, fichero activo, guardado) y de la app.
- Comandos en la paleta y botones de la barra de título que ejecutan un comando.
- Log del programa en Settings.

**Hecho cuando** Discord RPC muestra proyecto, rama y fichero, y su botón pausa y reanuda.

Comprobado en macOS: tests del host con un programa falso y otro real, un flujo sobre `rune::Runtime` y las escenas `extensions` y `settings-extension-program`. La extensión Discord RPC real descargó su binario, arrancó, se suscribió a los eventos y se pausó con su comando, sin Discord abierto. En la app, con Discord abierto, arranca sola, muestra proyecto, rama y fichero, y su botón pausa y reanuda. Linux y Windows, sin compilar ni probar.

### F2. Popover y primeras vistas: Spotify (hecha)

- Modelo de vista con parches por clave.
- `Flex`, `Stack`, `Grid`, `Scroll`, `Text`, `Icon`, `Image`, `Badge`, `Button`, `Divider`, `Spinner`, `Slider`.
- Popover anclado al botón de la barra (`anchored_fit`), con foco y cierre con Escape.
- Atajos de extensiones. La app los mira después de los suyos, así que los de Krad siempre ganan y no hace falta una lista única. Dos extensiones con el mismo atajo: se lo queda la primera y Settings lo dice. Un choque con un atajo de la app no se avisa.

**Hecho cuando** el popover de Spotify reproduce, busca con el slider sin saltos y no redibuja la ventana si no cambia nada.

Comprobado en macOS con tests: abrir, dibujar, parches que llegan durante la carga, clic, cierre, caída y vuelta del programa, y un slider que se mueve sin reconstruir la ventana. La escena `extension-popover` dibuja una vista igual a la de Spotify, vista en claro y oscuro. Probada a mano en la app. Linux y Windows, sin compilar ni probar.

Las imágenes llegan como fichero de la carpeta de la extensión (`Bundled`) o dentro del mensaje (`Png`, en base64). Solo se dibujan las que son PNG de verdad.

### F3. Vistas completas, terminales y preguntas: Docker (hecha)

- `List`, `Tree` y `Table` con filas bajo demanda (`virtual_rows`), `Form`, `Input`, `Toggle`, `Select`, `Details`, `Stream`, `Markdown`, `Terminal`.
- Zonas: barra lateral, panel lateral, utilidades del editor y pestaña de fichero.
- Restaurar vistas al abrir: barra lateral, panel lateral y pestañas. La de utilidades no se guarda, porque `ShownExtensionViews` no la tiene.
- Terminales de extensión, limitados a las carpetas permitidas y a su dueña.
- Menús contextuales.
- Confirmar, elegir y pedir texto a través de `PromptCommand::Raise`. El runtime y `dialogs/question.rs` ya conocen `PromptAsker::Extension`, así que no se porta `prompts.rs`. El texto multilínea se pide en una línea.

**Hecho cuando** Docker lista contenedores, sigue logs, abre un shell y sobrevive a un reinicio de Krad.

Se rechaza con un error que lo dice:

- Un terminal dentro de una vista (zona `View`). El elemento `Terminal` enseña una nota.
- Pedir un secreto. El runtime no admite secretos que no pida la propia app (`SecretFromOutside`).
- Abrir un fichero fuera de los proyectos abiertos. La app antigua lo permitía, y Docker lo usa para enseñar la copia de un fichero del contenedor.

Comprobado en macOS con tests: zonas, menús, preguntas y terminales, estos contra un runtime real en proceso. Las escenas `extension-tree`, `extension-parts`, `extension-side` y `extension-utilities` se han visto en oscuro. Linux y Windows, sin compilar ni probar.

Con la extensión Docker del índice, en una ventana real y un perfil aparte: instalar, confiar, listar, seguir logs, abrir un shell, recorrer ficheros, construir una imagen desde el menú de un Dockerfile, cancelar y confirmar un borrado, y reabrir la página y las pestañas tras reiniciar.

Quedan dos cosas para Jordi, en «Decisiones pendientes».

### F4. Herramientas para agentes (hecha)

- `connection/delegations.rs` pasa a la ventana `Request::Tools` y `Request::ExtensionTool`, y rechaza el resto al momento.
- `runtime/extensions/tools.rs` responde con las herramientas de las extensiones de confianza y ejecuta la que se pida. Si el programa está parado, lo arranca. La llamada lleva la carpeta del proyecto del agente.
- Una petición que llega antes de leer las extensiones espera, para que un agente que arranca con Krad no se quede sin ellas.
- Nunca se anuncian como solo lectura. Las destructivas llevan `destructiveHint`.

**Hecho cuando** un chat de Claude Code ve y usa una herramienta de Docker, y con el ajuste apagado no la ve.

Comprobado en macOS con tests y, con la extensión Docker en una ventana real, desde una terminal de Krad con el servidor `krad-ade-agents mcp`, el mismo que usa Claude Code: listar contenedores, reiniciar uno, fallar con uno que no existe y, con el ajuste apagado, no ver ni poder usar ninguna. Falta verlo en un chat de Claude Code. Los chats en un runner no las tienen: la ventana no recoge las peticiones de los runners.

### F5. Host kinds (hecha)

- `runtime/extensions/machines.rs` contesta a `MachineChannelWanted`: pide `ConnectMachine` a la extensión y entrega el canal o el motivo por el que no se puede (no instalada, desactivada, sin confianza, ya no ofrece ese tipo, el programa falló o se paró). Si las extensiones aún no se han leído, espera.
- El menú de espacios, la paleta y la pantalla vacía ofrecen «New … workspace» por cada tipo de máquina. El diálogo lista las máquinas, con las paradas al final y sin poder elegirse.
- El espacio se crea sin proyecto, igual que en la app antigua, y se conecta al mostrarse. «Add project» pide la ruta y la comprueba dentro de la máquina.
- Los espacios de una máquina admiten chats, terminales y ficheros como los de WSL (`is_remote_shell`, `matches_workspace`).
- Un build de desarrollo necesita el CLI de Linux (`just agents-linux`) para conectar; una versión publicada ya lo lleva.

**Hecho cuando** se abre un entorno en un contenedor con chat, terminal y ficheros, y desactivar Docker da un error claro en vez de dejarlo conectando.

Comprobado en macOS con tests y, con la extensión Docker en una ventana real y un contenedor Alpine arm64: crear el espacio, añadir un proyecto (y rechazar una ruta que no existe o que es un fichero), editar y guardar, un terminal, un chat y volver a conectar solo tras parar y arrancar el contenedor. Con Docker desactivada, el espacio dice «docker is disabled; enable it in Settings to reach this machine». El chat contestó con el `claude` falso de los tests. Después se repitió el recorrido desde un perfil nuevo (instalar Docker desde el índice, confiar, crear el espacio, proyecto, editor, terminal y chat) con un contenedor Debian arm64 y el Claude Code real: arranca dentro del contenedor y llega a la app su «Not logged in», porque no se copiaron credenciales; una respuesta del modelo queda sin probar.

F4 y F5 solo dependen de F1. Se pueden adelantar o repartir.

## Decisiones

1. **Las extensiones viven con la ventana**, como manda `CLAUDE.md`. Web e iOS no ven sus vistas, y sin ventana abierta no hay herramientas ni contenedores.
2. **API 1.3 con `wsl` en `HostInfo`.** A los programas de una API anterior se les manda el contexto sin entorno, porque un valor desconocido les rompería la lectura. Entra en F1, con `WorkspaceContext`.
3. **Zonas en F3:** primero barra lateral y pestaña de fichero, las que usa Docker. Panel lateral y utilidades del editor, al final de la fase.
4. **`extension-settings.json` lo escribe la ventana**, igual que antes. La lista de extensiones sigue en `settings.json` y solo cambia con comandos del runtime.

## Decisiones pendientes

Las decide Jordi. Mientras tanto, el código se queda como está.

1. **Abrir ficheros fuera de los proyectos.** La app antigua abría cualquier ruta que pidiera una extensión. Ahora se rechaza, y por eso falla «Open a copy» de Docker, que deja la copia en la carpeta temporal. Opciones: seguir rechazando, permitir también la carpeta temporal (la propuesta) o permitir cualquier ruta, como antes.
2. **Un terminal que abrió una extensión, tras reiniciar.** Se reabre como un shell local con el mismo título, igual que en la app antigua, porque el nodo guardado no recuerda el comando. El de un contenedor parece seguir dentro y no lo está. Opciones: dejarlo así o guardar una marca para enseñarlo como terminado (la propuesta), que toca `krad-domain` y `krad-runtime`.

## Visto de paso, fuera del port

Las herramientas de código parecen tener el mismo hueco. El catálogo las anuncia si el ajuste «Code tools» está encendido, como viene por defecto, pero `delegations.rs` responde `Unsupported` a `Request::Code`. Está leído en el código, no probado con un agente. Antes ese ajuste no cambiaba el catálogo; ahora sí. Las de memoria de los Kraddies no se anuncian nunca.

## Verificación

- Tests del host sin ventana con un programa falso; los antiguos sirven de guion (`trust`, `titlebar`, `tools`, `machines/reach`, `terminals`, `model`).
- Flujos en `krad-rune/tests/flows/extensions/` sobre `rune::Runtime`.
- `sdk/rust/examples/hello` como extensión mínima y las tres del índice a mano en macOS. Linux y Windows se marcan como no probados hasta que alguien los pruebe.
- Al cerrar cada fase, actualizar `crates/krad-rune/README.md` y la fila V12.
