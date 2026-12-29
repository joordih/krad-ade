# Krad para Android · Plan de desarrollo

**Objetivo de la primera entrega** — Desde un móvil o una tableta con Android 12 (API 31) o posterior, emparejar un ordenador, abrir un proyecto, conversar con sus agentes y decidir sobre sus solicitudes. Los agentes, los comandos y los archivos se ejecutan o permanecen en el ordenador. La distribución inicial será un APK firmado en un canal de pruebas.

**Estado** — Diseño acordado el 29 de diciembre de 2026. Las casillas representan trabajo pendiente. Los nombres de clases, los límites operativos y el contrato HTTP nuevo son propuestas de implementación.

## 1. Recorrido que debe funcionar de principio a fin

1. Ana escanea el QR de Krad Connect. Si deniega el acceso a la cámara, introduce la dirección y el código. Comprueba el nombre del ordenador antes de vincularlo.
2. En Inicio ve los agentes activos, las solicitudes pendientes, el uso disponible y las sesiones recientes. Abre un proyecto y crea un chat con el modelo y el esfuerzo que ofrece el ordenador.
3. Mientras recibe la respuesta, lee Markdown, copia un bloque de código, consulta la actividad de las herramientas y puede interrumpir el turno.
4. Abre un plan desde la Bandeja, pide una corrección y, cuando llega la nueva versión, la aprueba en modo Manual tras autenticarse.
5. Cambia de red y deja la app en segundo plano. Al volver, recupera los eventos pendientes sin duplicar mensajes ni aprobaciones. Si ya resolvió una solicitud en escritorio, desaparece de la lista de pendientes.
6. Cambia al segundo ordenador guardado. Ninguna conversación, autorización en curso ni respuesta tardía del primero puede afectar al segundo.

**Fuera del primer APK** — Terminal interactiva, explorador de archivos, Git, adjuntos, ejecución local, conexión directa a runners cloud, varios ordenadores activos simultáneamente, mensajes sin conexión, notificaciones push y autorizaciones permanentes. El primer APK tampoco requiere Android Auto.

## 2. Arquitectura y límites de lenguaje

Usar Gradle con scripts Groovy, catálogo de versiones y wrapper propio en `android/`. Probar Java 17 como nivel de lenguaje inicial en API 31. Fijar en el primer hito una combinación compatible de JDK de compilación, Android Gradle Plugin, Kotlin, Compose y Hilt. Registrar las versiones exactas que se hayan compilado y probado, incluidas las opciones de desugaring necesarias.

| Módulo | Responsabilidad | Depende de |
|---|---|---|
| `:domain` | Java puro. Entidades inmutables, reglas, interfaces de repositorio y casos de uso | Ningún módulo del proyecto |
| `:protocol` | Java puro. DTO, Jackson, tramas, negociación de versión y mensajes tipados | Ningún módulo del proyecto |
| `:data` | Java. OkHttp, WebSocket, almacenamiento, conversores, sincronización y repositorios | `:domain`, `:protocol` |
| `:presentation` | Java. ViewModels, estados de pantalla, acciones, navegación y validación de formularios | `:domain` |
| `:ui` | Kotlin exclusivamente para Compose UI y Foundation, incluidos componentes, pantallas y pruebas visuales | `:presentation` |
| `:app` | Java. Application, Activity, ensamblaje Hilt, ciclo de vida, autenticación, permisos y cámara | `:data`, `:domain`, `:presentation`, `:ui` |

Dentro de cada módulo, organizar por función, por ejemplo `pairing`, `sessions`, `chat`, `inbox` y `themes`. Mantener los DTO y tipos Android fuera del dominio. La extensión de Krad Connect corresponde al servidor Rust existente y queda fuera del cliente Android.

### Frontera entre Java y Compose

- La Activity Java obtiene los ViewModels mediante Hilt y llama a una función de montaje en `:ui` accesible desde Java. Esa función es el único puente necesario para instalar el contenido Compose.
- Un ViewModel expone `LiveData<ChatUiState>` inmutable y recibe acciones como `SendMessage`, `ChooseModel` o `ApprovePlan`. Java decide qué mostrar, qué navegación procede y si se permite ejecutar la acción.
- Compose observa con `observeAsState()`, dibuja y transmite gestos. Solo retiene estado visual efímero, como foco, desplazamiento y animación. El borrador del mensaje vive en memoria en el ViewModel Java.
- El análisis de Markdown, el resaltado, los temas JSON, la búsqueda, los reintentos, los servicios y la inyección se escriben en Java. Las bibliotecas externas pueden usar Kotlin internamente si ofrecen una API Java para el código no visual.
- Verificar en CI que solo `:ui` contiene fuentes Kotlin propias, que los scripts son Groovy y que el grafo del APK excluye Material 2, Material 3 y sus componentes. Revisar también dependencias transitivas y el APK optimizado.

Referencias de implementación: [arquitectura Android](https://developer.android.com/topic/architecture/recommendations), [estado en Compose](https://developer.android.com/develop/ui/compose/state) y [versiones de Java en Android](https://developer.android.com/build/jdks).

## 3. Patrones de ZenMap trasladados a Krad

Se toma como referencia el [código Java de ZenMap en 88114a7](https://github.com/joordih/ZenMap/tree/88114a71e60a9d4b834e9e11cb20a4ffb8f2de67/src/main/java/dev/joordih/zenmap). La columna central describe el uso previsto en Android.

| Referencia de ZenMap | Aplicación en Krad | Cómo comprobarla |
|---|---|---|
| Strategy y las estrategias por nodo | Estrategias Java para tipos de solicitud y eventos. Cada una transforma una entrada concreta en estado o respuesta | Añadir una variante de prueba sin modificar las pantallas |
| Factory y registro de `StrategyFactory` | Inyectar un mapa tipado por tipo de solicitud mediante `@IntoMap`. Una fábrica resuelve la estrategia o devuelve «no compatible» | Claves duplicadas detectadas al compilar y variantes desconocidas sin acciones habilitadas |
| Provider, anotaciones de prioridad y ciclo de vida de `ProviderManager` | Proveedores Hilt en Java. Dependencias de arranque explícitas, apertura y cierre de recursos por conexión | Cambiar de ordenador cancela solicitudes y libera el socket anterior |
| `NodeRepository<T>` y `NeoObjectRepository<T>` | Contratos por capacidad, como `SessionRepository`, `ChatRepository` y `ThemeRepository`, con implementaciones reales y simuladas | Probar casos de uso sin red ni Android |
| `RouteService` y coordinación de `NodeManager` | Casos de uso Java como `StartChat` y `ResolveRequest`. Un coordinador serializa las transiciones de conexión | Probar reglas y carreras sin instanciar una Activity |
| Singleton de configuración, `ConfigurationFactory`, secciones y conversores | Configuración tipada por equipo, apariencia y conexión. Instancias con alcance definido por Hilt | Dos equipos con identificadores de sesión iguales conservan estados separados |
| `ConfigProvider`, `AbstractConfigProvider` y `YamlConfigProvider` | Fuentes intercambiables de temas incluidos, importados y remotos. Compartir validación por composición | Las tres fuentes producen el mismo tema para el mismo JSON |
| `HttpDataFetchStrategy`, `JsonUtils` y adaptadores de `Track` | Transporte OkHttp con validación TLS, un único códec Jackson y conversores explícitos entre DTO, dominio y presentación | Validar mensajes reales anonimizados y rechazar un certificado inválido |

Usar [Hilt en Java](https://developer.android.com/training/dependency-injection/hilt-android) y [multibindings de Dagger](https://dagger.dev/dev-guide/multibindings.html). El grafo se construye al compilar. El registro de estrategias no será estático ni dependerá de explorar clases por reflexión. La configuración de aplicación podrá compartirse durante el proceso, pero cada conexión tendrá sus propios permisos, credenciales, contadores y estado.

## 4. Krad Connect y estado en tiempo real

Fuentes del contrato: [esquema del runtime](../sdk/schema/krad-runtime-protocol.json), [rutas HTTP](../crates/krad-web-listener/src/routes.rs), [cliente iOS](../ios/Krad/Runtime/RuntimeClient.swift), [tramas](../ios/Krad/Runtime/Frames.swift) y [permisos por comando](../crates/krad-protocol/src/permission.rs). Ante discrepancias, probar contra el servidor Rust de la revisión compatible.

| Paso | Operación Java | Condición de éxito |
|---|---|---|
| Emparejar | Validar QR o dirección y código, confirmar destino y enviar `POST /pairing` con `code`, `install` y `device` | Conservar la credencial `krad-pairing` únicamente para su origen |
| Conectar | Abrir `wss://…/runtime` con origen y credencial correctos. Enviar `hello` y validar `welcome` o `refused` | Versión compatible y permisos conocidos antes de habilitar acciones |
| Sincronizar | Numerar peticiones desde `first_request`. Suscribirse y aplicar la instantánea inicial y los eventos por `seq` | Cada respuesta se asocia a su petición y generación de conexión |
| Recuperar | Si se conserva el estado en memoria y coincide `run`, solicitar eventos desde la última secuencia aplicada | Tras cambio de runtime, hueco irrecuperable o muerte del proceso, reconstruir desde una instantánea completa |
| Cambiar de equipo | Invalidar primero la generación anterior, cancelar operaciones, limpiar datos de sesión y abrir el nuevo enlace | Ignorar mensajes tardíos incluso si coinciden los identificadores |
| Desvincular | Solicitar `DELETE /pairing` cuando sea posible y borrar credenciales y temas remotos locales | Distinguir eliminación local de revocación confirmada por el ordenador |

### Procesamiento y recuperación

1. OkHttp transporta mensajes binarios. El primer byte distingue JSON de salida de terminal. Decodificar el tipo 1 con Jackson. Ignorar el tipo 2 sin suscribirse a terminales. Limitar tamaño, profundidad y colas. Rechazar tramas truncadas y tolerar campos adicionales compatibles.
2. Un ejecutor Java secuencial aplica eventos ordenados. Los efectos de red y lectura de archivos no deben bloquearlo. Separar el procesamiento íntegro de los eventos de la frecuencia de actualización visual. LiveData publica estados ya consolidados, nunca una secuencia de fragmentos que puedan perderse al agrupar notificaciones.
3. En segundo plano, conservar solo el estado permitido en memoria y cerrar la conexión cuando deje de ser necesaria. Al volver, reconectar con espera progresiva y variación aleatoria. Suspender los reintentos ante credencial revocada o versión incompatible.
4. Si se pierde la conexión tras enviar una orden sin recibir confirmación, mostrar resultado pendiente de comprobar. Sincronizar antes de ofrecer repetirla. Nunca reenviar automáticamente un mensaje, una creación de sesión o una aprobación de resultado incierto.

### Privacidad y permisos

- HTTPS y WSS para equipos remotos. Mantener la validación del certificado y del nombre del equipo, también al usar una dirección de conexión alternativa. Evitar redirecciones con credenciales hacia otro origen.
- Proteger el token cifrado con una clave de [Android Keystore](https://developer.android.com/privacy-and-security/keystore). Excluir de copias de seguridad y registros credenciales, QR, prompts y respuestas. Evitar persistir conversaciones mediante estado restaurable de Android, caché HTTP o informes de errores.
- Exigir permisos vigentes del servidor. `read` permite consultar, `drive` controla sesiones y `answer` permite responder. Deshabilitar operaciones no concedidas. No exigir permisos de administrador para el flujo normal.
- Conservar en disco emparejamientos, preferencias y temas. Los mensajes, el historial de avisos y los borradores permanecen en memoria. Al recrear una pantalla, recuperar el estado del ViewModel. Al morir el proceso, volver a sincronizar.

## 5. Interfaz propia de Krad

Diseñar desde cero sobre Compose UI y Foundation. Tomar del escritorio la jerarquía de paneles y la legibilidad del código, y de iOS el acceso rápido a conversaciones y solicitudes. Usar [Inter e IBM Plex Mono](../assets/fonts) y los [iconos de Krad](../assets/icons) con sus licencias. Mantener los textos de producto en inglés según la guía del repositorio. Los nombres en español de este documento describen la experiencia.

### Navegación adaptativa

| Superficie | Móvil | Tableta con ancho suficiente |
|---|---|---|
| Inicio | Selector de ordenador, actividad, recientes y resumen de uso | Resumen y detalle de actividad simultáneos |
| Sesiones | Lista agrupada por proyecto y chat a pantalla completa | Lista y conversación en dos paneles |
| Bandeja | Pendientes primero, historial y acceso al contexto | Solicitudes a la izquierda y detalle a la derecha |
| Búsqueda global | Acceso en la cabecera de los tres destinos | Resultados junto al detalle seleccionado |
| Ajustes | Desde el selector de equipo, sin añadir una cuarta pestaña | Panel con gestión de equipos y temas |

La búsqueda inicial cubre proyectos, sesiones y agentes presentes en memoria. Señalar ese alcance. El ViewModel Java conserva el destino, la selección y la pila de cada sección. Cambiar el ancho de ventana conserva el chat y el borrador sin abrir otra sesión. Volver desde una solicitud devuelve al usuario a su posición en la bandeja.

### Componentes y estados

- Construir `KradTheme`, botones, campos, barras, pestañas, paneles, menús, diálogos, indicadores y avisos propios. El [sistema de diseño personalizado de Compose](https://developer.android.com/develop/ui/compose/designsystems/custom) sirve de referencia para suministrar colores, medidas y tipografía.
- Chat con lista de mensajes identificados por claves estables. Al recibir texto, desplazar automáticamente solo si el usuario estaba al final. Mostrar un acceso al contenido nuevo si está leyendo mensajes anteriores.
- Editor multilínea de altura limitada con desplazamiento interno. Mantener visibles modelo, esfuerzo, envío o interrupción, incluso con teclado abierto y texto ampliado. Habilitar únicamente opciones ofrecidas por el agente.
- Diseñar estados vacío, conectando, sincronizando, activo, interrumpido, sin permisos, desconectado e incompatible. Ofrecer una acción concreta al recuperarse de cada error.
- Verificar TalkBack, foco y recorrido de teclado, ampliación de fuente, orientación, áreas táctiles y contraste. Acompañar el color de los estados con texto o iconos accesibles.

## 6. Catálogo de temas JSON

El [catálogo de escritorio](../crates/krad-palette/src/library.rs) combina 26 archivos de [assets/themes](../assets/themes) con Krad Light y Krad Dark generados en Rust. El servidor actual ofrece `/theme.css` para el tema activo. La sincronización del catálogo personal requiere una ruta nueva.

1. **Incluidos.** Generar en el repositorio un catálogo JSON reproducible desde la biblioteca de escritorio sin temas de usuario. Empaquetar el resultado con Android para que el APK funcione sin el ordenador ni un compilador Rust. CI comparará identificadores y valores con el escritorio. El recuento inicial es 28 y crecerá con el catálogo original.
2. **Importados.** Abrir un archivo con el selector de documentos del sistema. Validar en Java identificador, nombre, apariencia, créditos, colores de interfaz, sintaxis y terminal, incluidos los 16 colores ANSI. Mostrar una vista previa. Ante JSON inválido o excesivo conservar el tema anterior. Solicitar confirmación antes de reemplazar una importación.
3. **Remotos.** Proponer `GET /themes` en Krad Connect con validación de origen, emparejamiento y permiso `read`. Devolver JSON versionado con el identificador activo y las definiciones personales del equipo. No exponer rutas locales ni configuraciones ajenas al tema. Actualizar al conectar y al solicitar recarga. Mantener `/theme.css` sin cambios para iOS y web.
4. **Compatibilidad.** Tratar una ruta ausente, una respuesta HTML de un servidor antiguo o una versión incompatible como catálogo remoto no disponible. Mantener el chat y la selección local. Una denegación de acceso requiere revisar permisos, sin intentar saltarlos.
5. **Selección.** Separar temas por origen e identificador. Los remotos se asocian al ordenador emparejado. Permitir elegir uno o seguir el del equipo activo. Si falta, usar la última copia válida de ese equipo o un tema integrado. Conservar créditos y colores de terminal aunque la primera entrega aún no tenga terminal.

**Prueba de aceptación** — Importar [Krad Dusk](../assets/themes/builtin/krad-dusk.json), comparar sus valores con escritorio y alternar dos ordenadores que comparten un identificador de tema con distintos colores. Desconectar uno y comprobar que el otro conserva su selección.

## 7. Decisiones y aprobación de planes

La [implementación iOS de solicitudes](../ios/Krad/Features/Chat/AskCard.swift) distingue preguntas, permisos, variantes ACP, planes y enlaces. El cliente Android presentará solo operaciones reconocidas y compatibles con el agente.

| Solicitud | Acción en Android | Autenticación local |
|---|---|---|
| Pregunta | Mostrar las opciones y campos admitidos, validar y enviar una respuesta | Sin desafío adicional |
| Permiso | Conceder una vez o rechazar. Ocultar las autorizaciones permanentes | Antes de conceder |
| Permiso ACP | Usar el identificador de la opción si su semántica puntual es inequívoca. Remitir opciones ambiguas al ordenador | Antes de conceder |
| Plan | Leer completo, pedir cambios, rechazar o elegir un modo disponible | Antes de aprobar cada versión |
| Solicitud desconocida o sensible no compatible | Mostrar el motivo y remitir al ordenador | Sin envío desde Android |

**Modos de aprobación** — Seleccionar Manual de forma predeterminada en cada plan. Manual solicita confirmación para ediciones y comandos. Aceptar ediciones permite modificar archivos sin consultar cada cambio. Automático deja al agente avanzar y preguntar cuando lo considere necesario. Explicar el alcance antes de confirmar. Si Manual no está disponible, pedir una elección explícita, sin subir automáticamente de privilegios.

**Secuencia de aprobación** — Mostrar equipo, proyecto, agente, operación y modo. Vincular el desafío de [BiometricPrompt](https://developer.android.com/identity/sign-in/biometric-auth) a la conexión, solicitud y contenido mostrado. Admitir biometría fuerte o credencial del dispositivo. Tras el éxito, volver a verificar permisos, identidad, vigencia y contenido antes de enviar una sola respuesta. Si cambió el plan, otro cliente respondió, se perdió la conexión o se canceló el desafío, invalidar la aprobación. Sin autenticación disponible, permitir consultar y rechazar, y dejar la concesión para el ordenador.

## 8. Hitos y criterios de aceptación

Cada fila termina con una demostración verificable. Los hitos de interfaz pueden empezar con datos ficticios mientras se implementa el transporte. La ampliación de temas en el servidor se puede desarrollar en paralelo con el cliente una vez fijado el contrato.

| Hito | Requiere | Entregable y prueba de salida |
|---|---|---|
| H0 · Base | Diseño confirmado | Seis módulos, wrapper, versiones fijadas y controles de lenguaje. Una pantalla Compose observa un ViewModel Java inyectado en API 31 |
| H1 · Contrato | H0 | DTO, códec y servidor simulado. Negociación, versiones incompatibles, duplicados, huecos y reinicio cubiertos por pruebas JVM |
| H2 · Diseño | H0 | Componentes propios, tres destinos, búsqueda, panel doble, 28 temas e importación local. Demo navegable en móvil y tableta |
| H3 · Conexión | H1 y base visual de H2 | QR y entrada manual contra Krad Connect real. Alternar dos equipos, revocar uno, rotar y reconectar sin mezclar datos |
| H4 · Chat | H3 | Crear y continuar sesiones, cambiar modelo y esfuerzo, recibir Markdown en directo, copiar código e interrumpir una respuesta |
| H5 · Bandeja | H4 | Resolver una pregunta y un permiso puntual. Probar los tres modos de plan, autenticación cancelada y aprobación simultánea desde escritorio |
| H6 · Temas remotos | Contrato del catálogo, H2 y H3 para integración | Sincronizar temas personales con permiso de lectura. Mantener funcional el APK contra un servidor anterior y probar clientes iOS y web |
| H7 · Distribución | H0–H6 | Compilación optimizada y firmada, instalación limpia y actualización en dispositivos reales, revisión independiente y guía de pruebas |

### Controles de entrega

- [ ] **Construcción.** Desde `android/`, ejecutar `./gradlew clean test lint assembleDebug` y `./gradlew connectedDebugAndroidTest` una vez creado el proyecto. Comprobar el árbol de dependencias y que las pruebas del dominio y del protocolo funcionan en JVM sin emulador.
- [ ] **Red.** Con un servidor simulado para OkHttp, cubrir código caducado, límites de intentos, certificado incorrecto, credencial revocada, mensajes fuera de orden, respuesta tardía y desconexión después de enviar. Contrastar las tramas con el runtime real.
- [ ] **Seguridad.** Verificar que cambiar de equipo durante la autenticación impide el envío. Inspeccionar registros, copias, archivos y estado restaurado con datos ficticios. Ningún token ni mensaje debe aparecer en claro.
- [ ] **Interfaz.** Probar API 31 y una versión estable reciente, móvil y tableta, teclado abierto, ventana redimensionada, TalkBack y texto grande. Capturar las pantallas principales en claro y oscuro y recorrer todos los temas con una prueba automatizada.
- [ ] **Estabilidad.** Reproducir conversaciones largas y ráfagas de eventos. Medir tiempos de apertura, fluidez durante streaming y memoria tras cambios repetidos de equipo. Registrar dispositivo y resultados como referencia para detectar regresiones.
- [ ] **Servidor.** Si cambia Rust, ejecutar formato, compilación, lint y pruebas de las crates afectadas conforme a [CLAUDE.md](../CLAUDE.md). Incluir acceso sin token, permiso insuficiente y respuesta válida de `GET /themes`.
- [ ] **APK.** Ejecutar `./gradlew :app:assembleRelease` con credenciales de firma fuera del repositorio. Verificar la firma, probar la deserialización Jackson con R8 activo y registrar versión, hash, matriz de dispositivos y fallos conocidos. Entregar el APK por el canal de pruebas acordado.

**Definición de terminado** — El recorrido de la sección 1 se completa en móvil y tableta contra un ordenador real. El informe de pruebas identifica versiones y dispositivos, controles superados, límites y problemas pendientes. La publicación en Google Play queda para una decisión posterior.
