# 03 — Skill generada según el motor e instalada por cliente

Estado: done (verificado solo por compilación; tests escritos sin ejecutar, por decisión del usuario) · Prerrequisitos: 01
Execution: medium | review: que la skill no nombre motores ni modos que no estén instalados

## Resultado

Cuando `Plan.Skill` está activo, el instalador escribe `unicorn/SKILL.md` en la carpeta de skills de cada cliente elegido, con el alcance elegido. El texto se adapta a `Plan.Engine`.

## Diseño

- **Fuente única:** `skills/unicorn/SKILL.md` pasa a ser la plantilla, con marcadores de línea para el motor. Formato sugerido: líneas que terminan en `<!-- engine: any -->`, `<!-- engine: none -->`, `<!-- engine: potion -->` o `<!-- engine: qwen -->`. Al generar, se eliminan los marcadores.
- **Texto según el motor:**
  - `none`: no se mencionan `semantic`, `hybrid`, potion, qwen ni `SEMANTIC:`. Se puede indicar que la búsqueda es léxica.
  - `potion` o `qwen`: se nombra solo ese motor. La línea queda como: "This install has a local `<motor>` engine: use `--mode semantic` for conceptual queries or `--mode hybrid` to combine; `SEMANTIC: timeout` = lexical fallback."
- **El repo queda usable:** `skills/unicorn/SKILL.md` sigue siendo válido para quien la copie a mano. Por eso los marcadores tienen que ser comentarios HTML.
  - Alternativa, si los comentarios estorban: `skills/unicorn/SKILL.template.md` como plantilla, y `SKILL.md` generado para el motor `none`.
- **Embebido:** `go:embed` solo ve dentro del módulo, así que el script de compilación del paso 05 copia la plantilla a `installer/payload/`, igual que el binario. También vale que el módulo Go esté en la raíz del repo; esa decisión se toma en este paso.
- **Destinos:**
  - Alcance `project`: la carpeta de skills de cada cliente, según `../liteSpec/profiles.go` (`.claude/skills`, `.agents/skills`, etc.), más `unicorn/SKILL.md`. Las carpetas compartidas (`.agents/skills` la usan Codex, Antigravity y Zed) se escriben una sola vez.
  - Alcance `user`: la carpeta de skills de usuario de cada cliente, por ejemplo `~/.claude/skills`. Se verifican en la documentación de cada cliente. Si un cliente no tiene skills de usuario documentadas, el asistente lo informa y lo omite.
- **Reinstalación:** se reemplaza `SKILL.md`. Las demás skills de la carpeta no se tocan.

## Tareas

- [x] Plantilla con marcadores, y `SKILL.md` del repo válido.
- [x] Generador por motor.
- [x] Destinos de proyecto y de usuario por cliente, con las rutas de usuario verificadas y registradas en este paso.
- [x] Tests:
  - con `none`, el texto no contiene `semantic`, `hybrid`, `potion` ni `qwen` (sin distinguir mayúsculas);
  - con potion, no contiene `qwen` ni `rerank`;
  - con Qwen, no contiene `potion`;
  - escritura deduplicada en `.agents/skills`;
  - otras skills preservadas.

## Aceptación

- `go test ./...`.
- La skill generada para `none` y para potion tiene 25 líneas o menos.

## Continuación

Implementado (2026-11-28). Verificación: solo compilación. `gofmt -l .`: sin diferencias. `go build` y `go vet` pasan sobre una copia con el cambio de firma aplicado; en `installer/` fallan únicamente en `install.go:35` (llamada con la firma vieja). No se corrió `go test`.

- `skills/unicorn/SKILL.md` es la plantilla: la línea de `status` se reemplazó por tres líneas con marcador `<!-- engine: none|potion|qwen -->` (el marcador `any` también se admite). Generada mide 24 líneas.
- `installer/skill.go`: `renderSkill`, `skillRoots` (deduplica carpetas compartidas), `installSkills`, `writeSkill`, y el mapa `userSkillDirs`. Tests en `skill_test.go` (incluye leer la plantilla real del repo).
- Cambio compartido necesario: `installSkills(plan Plan, env environment, ui UI) error` (necesita `env.payload` y `env.userHome`); `install.go:35` debe llamar `installSkills(plan, env, ui)`.
- La plantilla se lee de `payload/SKILL.md`; el paso 05 debe copiar `skills/unicorn/SKILL.md` ahí.
- Para plegar en `clients.go`: `userSkillDirs` (relativo al home): Codex `.agents/skills`, Claude Code `.claude/skills`, GitHub Copilot `.copilot/skills`, Cursor `.cursor/skills`, OpenCode `.config/opencode/skills`, Qoder CLI `.qoder/skills`, Gemini CLI `.gemini/skills`, Antigravity `.gemini/config/skills`, Qwen Code `.qwen/skills`, Cline `.cline/skills`.
- Sin ruta de usuario confirmada (se omiten con aviso): Devin Local, ADE, Zed, MiniMax Code.
- Fuentes: developers.openai.com/codex/skills; code.claude.com/docs/en/skills; docs.github.com/en/copilot/concepts/agents/about-agent-skills; cursor.com/docs/context/skills; opencode.ai/docs/skills; docs.qoder.com/cli/Skills; geminicli.com/docs/cli/skills; antigravity.google/docs/skills.md; qwenlm.github.io/qwen-code-docs (skills); docs.cline.bot/customization/skills.
- Desvío: el repo `SKILL.md` muestra las tres líneas de motor a la vez (es válido, pero ambiguo para quien lo copie a mano).

- Integración (principal):
  - `userSkillDirs` pasó a `Client.UserSkills` en `clients.go`.
  - Las líneas de motor de `skills/unicorn/SKILL.md` se reescribieron como condicionales ("`SEMANTIC: potion` in `unicorn status`…"). Así la copia manual del repo se puede leer bien.
  - Para `none` el texto queda sin `semantic`. Simulé el generador: 24 líneas por motor, sin palabras prohibidas.

Executed: executor-then-principal; corrections: 0.
Docs: instalador — la skill se genera desde `skills/unicorn/SKILL.md` con marcadores `<!-- engine: none|potion|qwen|any -->`; las carpetas de usuario por cliente están en `clients.go`.
