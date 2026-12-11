# 03 · Leer Copilot Chat de VS Code

**Resultado.** Los chats locales de Copilot en VS Code aportan al proyecto de su espacio de trabajo, separados de Copilot CLI. Requiere identidad por mensaje y marca de relectura.

## Tareas

- [ ] Resolver el directorio de datos de usuario de VS Code en Windows, Linux y macOS. Relacionar `User/workspaceStorage/<id>/chatSessions/` con el `workspace.json` del mismo espacio. [Ubicaciones por espacio](https://github.com/microsoft/vscode/issues/334228).
- [ ] Leer el registro de operaciones `.jsonl`, formato predeterminado desde la versión 1.109. Reconstruir el estado completo del chat antes de extraer turnos, porque una línea es una operación y no un mensaje. Cuando el archivo cambia, releerlo entero y dejar que la identidad filtre lo conocido. [Almacén de VS Code](https://github.com/microsoft/vscode/blob/main/src/vs/workbench/contrib/chat/common/model/chatSessionStore.ts).
- [ ] No leer el `.json` plano. Es el formato anterior, aunque VS Code todavía lo escribe si se desactiva `chat.useLogSessionStorage`. Documentarlo como límite.
- [ ] Usar los ID de sesión y de solicitud del cliente. Omitir ventanas sin proyecto, espacios con varias raíces sin atribución y entradas que solo apuntan a un proveedor externo sin conversación local.
- [ ] Registrar un nombre de agente distinto del de Copilot CLI. Documentar cobertura y límites en `.litespec/docs/memoria.md` e `index.md`. VS Code Insiders y derivados no están incluidos.

## Verificación requerida

- [ ] Aplicar la matriz del índice. Incluir cambio de título, respuesta en fragmentos y dos proyectos. Cada pregunta queda con su respuesta reconstruida en el proyecto correcto.
- [ ] Respuesta todavía en curso en la primera pasada y completa en la segunda: se recoge la versión final sin repetir los turnos anteriores.
- [ ] Operación desconocida o registro truncado: se omite ese chat sin afectar a otros ni al lector de Copilot CLI.

**Continuación.** Sin ejecutar. Confirmar los tipos de operación del registro en la versión vigente.
