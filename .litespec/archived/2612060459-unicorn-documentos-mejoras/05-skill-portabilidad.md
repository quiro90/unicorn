# 05 · Guía de la skill con margen, y repaso de portabilidad

## Resultado

- La guía de la skill nombra documentos y comprimidos y deja margen debajo de 450 tokens, sin perder ninguna instrucción.
- El código sensible a separadores de ruta está revisado.

## Prerrequisito

Del paso 01: el comportamiento del `Read` de documentos, que la guía puede dar por sentado.

## Tareas

- [x] Reescribir la guía (`skills/unicorn/SKILL.md`) más compacta, con una línea sobre documentos y comprimidos. Pasa `every_command_in_the_skill_is_whitelisted` y `TestRepoSkill`.
- [x] Repasar `content::{resolve, split}`, `walk::expand` y `builtin/files.rs` para Unix (`/` como único separador; nombres con `\`), con tests que no dependan del sistema.
- [x] Docs: si cambia algo visible, `hook.md` o `cli.md`.

## Aceptación y verificación

- Tests de Rust y Go.
- La CI de la próxima release corre los tests en Ubuntu y macOS: pendiente de esa corrida.
- Resultado (2026-12-06): la guía ocupa 430 tokens (antes 449) con la línea de documentos y comprimidos; pasan `every_command_in_the_skill_is_whitelisted` y `TestRepoSkill`. Sin cambios visibles en `hook.md` ni `cli.md`.
- Portabilidad: `content::resolve`, `candidate_visits` y `walk.rs` parten rutas con `Path::components`; `archive::split`, `Format::of` y los nombres de entradas aceptan `/` y `\` y normalizan a `/`. Ningún test nuevo escribe rutas de Windows a mano. Límite conocido: en Unix, un archivo con `\` en el nombre que siga a un nombre de comprimido se toma como ruta interna en `split` pero no en `resolve`.
