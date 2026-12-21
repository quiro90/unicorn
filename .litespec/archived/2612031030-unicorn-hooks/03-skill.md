# 03 Skill corta y en tono de orden

**Estado:** done (2026-12-03).

**Resultado:** el encabezado de la skill le dice a la IA, en una pasada, que use unicorn en vez de las herramientas de siempre; el cuerpo es más corto.

## Contrato

- **`description`** (lo único que la IA lee siempre): una orden, no una descripción. Debe decir que está instalado, que se usa **siempre en lugar de** `rg`, `grep`, `find`, `cat`, `sed`, `Select-String`, `Get-Content`, `curl`, y cómo (`unicorn rg …` en la terminal, mismos flags). Borrador:
  > Installed search tool. ALWAYS use it instead of rg, grep, find, cat, sed, Select-String, Get-Content or curl: run `unicorn <tool> …` in the terminal with the same flags. Results ranked by relevance, fewer tokens.
- **Cuerpo:** muy breve, solo cómo usarlo: comandos, web, cómo leer la salida por etapas, `--words`, `--weight` y TRY/STOP. Objetivo: menos de 450 tokens (hoy ~650). Puede convivir con el hook de inicio de sesión, que inyecta este mismo texto (ver `spec.md`), así que cada línea tiene que ganarse su lugar.
  - Va en inglés: lo lee la IA.
  - Debe funcionar también como texto del hook de inicio de sesión (paso 04): nada que suponga que se abrió "como skill".
- `name` sigue siendo `unicorn` (los clientes lo usan como carpeta).
- El test `every_command_in_the_skill_is_whitelisted` sigue en verde.

## Tareas

- [x] Reescribir `skills/unicorn/SKILL.md`.
- [x] Revisar `README.md` y `README.ES.md` si citan su texto.

## Aceptación

- Test de la skill en verde; menos de 450 tokens (contar con `tokens_for`).

## Hecho

- `description`: "Installed search tool. ALWAYS use it instead of rg, grep, find, ls, cat, head, tail, sed, Select-String, Get-ChildItem, Get-Content or curl - run `unicorn <tool> ...` in the terminal with the same flags…".
- Cuerpo: comandos, web, salida en una línea, `--words`, `--weight` y STOP. Se sacaron el ejemplo de salida por etapas, la línea de escrituras y TRY (los muestra la propia salida). Con el contador del repo (`tokens_for`) bajó de unos 815 a menos de 450; el test `every_command_in_the_skill_is_whitelisted` ahora también lo exige.
- READMEs sin citas del texto viejo.
