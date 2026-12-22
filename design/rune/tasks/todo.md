# Entregas de Rune v2

**Alcance de la primera entrega.** Kraddies y Automations (V09, T13 y T14) quedan aplazados por decisión del usuario. La galería conserva las dos escenas de desarrollo. Las nueve escenas restantes entran en la aceptación visual de esta entrega. De los 56 comandos de GPUI, 53 siguen en alcance y tres deben permanecer ocultos en Rune.

Aplicar el [protocolo de comparación](plan.md) en cada tarea visual. Marcarla solo con evidencia visual y funcional. Los números entre paréntesis indican dependencias.

## A · Referencia y base nativa

- [ ] **T01 · Inventario.** Registrar los once lienzos v2, sus estados y controles. Preparar datos deterministas para cada recorrido y comprobar que dos ejecuciones capturadas en el mismo instante coinciden. Caracterizar los flujos equivalentes en GPUI con perfil aislado.
- [ ] **T02 · Ventana Rune (01).** Resolver R0 y probar R1. Verificar métricas de fuentes, escala, recorte, controles de ventana, foco, teclado, IME y portapapeles. Comparar una fila de sesión con icono, texto y estado antes de componer la ventana completa.
- [ ] **T03 · [Motion](../redesign/RuneMotion.dc.html) (02).** Reproducir el lienzo como banco nativo de pruebas. Ejecutar por fila y con Play all. Verificar instant, snap, settle, reflow, glide, morph, pop, roll y drift contra sus curvas y tiempos de estabilización. Con movimiento reducido comprobar el fundido de 180 ms en lugar del desplazamiento.

## B · Primera sesión de extremo a extremo

- [ ] **T04 · [Session](../redesign/RuneSession.dc.html) (03).** Alternar el lateral y las pestañas superiores, seleccionar otra sesión y volver. Comprobar posición del indicador, título, estado de actividad y conservación del desplazamiento.
- [ ] **T05 · [New Chat](../redesign/RuneNewChat.dc.html) (04).** Cambiar de juego en Arcade, abrir la paleta, filtrar, navegar por teclado y cancelar. Verificar retorno de foco. Elegir plantilla, modelo y permisos y enviar una sola vez.
- [ ] **T06 · Conversación (05).** Reproducir texto progresivo, herramientas plegables, copia, contadores, selector de modelo y panel de workers. Verificar que al terminar se vacía la cola de texto en 90 ms y que recargar historial evita animaciones de llegada.
- [ ] **T07 · [Attention](../redesign/RuneAttention.dc.html) (06).** Transformar el compositor en solicitud, filtrar la bandeja, responder y comprobar contador, historial, estado vacío y restauración del borrador. Repetir con respuesta concurrente desde otro cliente y comprobar que solo se acepta una.
- [ ] **T08 · Panel derecho de Session (04).** Alternar Changes y Terminal. Comprobar diff, selección, entrada, copia y redimensionado con una sesión real. Verificar que al volver permanece el mismo PTY y que el panel conserva su estado.

## C · Vistas especializadas

- [ ] **T09 · [Review](../redesign/RuneReview.dc.html) (08).** Seleccionar una solicitud y recorrer Overview, Changes, Pipeline y Commits. Abrir un hilo y probar aprobación, error y bloqueo de merge con proveedores de prueba de GitHub y GitLab.
- [ ] **T10 · [Variants](../redesign/RuneVariants.dc.html) (09).** Comparar cuatro intentos, abrir un diff, elegir ganador y comprobar su persistencia. Validar Undo con datos desechables y verificar que recupera el trabajo anunciado antes de darlo por disponible.
- [ ] **T11 · [Editor](../redesign/RuneEditor.dc.html) (08).** Cambiar de ADE a Editor, abrir un archivo, inspeccionar un diagnóstico, probar Quick fix y Ask the agent. Alternar Terminal, Problems y Activity y volver a ADE conservando selección y cambios sin guardar.
- [ ] **T12 · [Notes](../redesign/RuneNotes.dc.html) (11).** Navegar por Vault, alternar Read y Edit, seguir una fuente y volver. Guardar y reabrir la nota. Simular error de escritura y comprobar que se conserva la edición.
- Aplazado · **T13 · [Kraddie](../redesign/RuneKraddie.dc.html) (06).** Cambiar de perfil, verificar actividad, Trail y Compass. Abrir Studio, iniciar chat y ejecutar Rounds con el perfil seleccionado. Comprobar que la memoria corresponde a ese perfil.
- Aplazado · **T14 · [Automations](../redesign/RuneAutomations.dc.html) (13).** Seleccionar una rutina y contrastar disparadores, instrucciones, permisos y worktree. Ejecutar Run now en entorno aislado y comprobar transición, resultado e historial tras reabrir.
- [ ] **T15 · [Settings](../redesign/RuneSettings.dc.html) (05).** Buscar Harnesses, cambiar el predeterminado y comprobar un chat nuevo. Probar Appearance, fuentes y material de ventana. Verificar persistencia y retorno a la sesión original.

## D · Cierre

- [ ] **T16 · Regresión (07, 09–15).** Repetir las once comparaciones. Revisar V01–V12 y cada comando por origen, contexto y atajo. Añadir pruebas focalizadas de interacción, desconexión y recuperación. Registrar por plataforma qué se verificó y qué queda pendiente.
- [ ] **T17 · Candidato (16).** Ensayar GPUI → Rune → GPUI con una copia del perfil. Comparar sesiones, notas, ajustes y distribución de paneles. Bloquear la distribución si hay pérdida de datos, acciones simuladas o diferencias visuales pendientes.
