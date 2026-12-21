# Hook · Reescribir cadenas de lecturas

Estado del cambio: **done** (2026-12-07). Explore confirmado el 2026-12-07. Implementación autorizada el 2026-12-07 («Sí, implementá»), para el paso único. Archivo autorizado el 2026-12-07 («archiva el spec luego lo reviso e itero»).

**Cierre.** Se verificó el paso único: tareas, tabla de Aceptación en tests y suite completa en verde. La documentación viva quedó en `.litespec/docs/hook.md` (viñetas "Cadenas" y "Todo o nada"). El índice ya enlaza esa nota y no cambia. Límite: la prueba en Claude Code con el hook reinstalado sigue opcional y a cargo del usuario. Las iteraciones posteriores van en un spec nuevo.

## Objetivo y acuerdo

Claude Code junta varias lecturas en una sola llamada a `Bash` para ahorrar turnos, por ejemplo:

```
cd "/c/…/unicorn" && ls crates/unicorn-core/src/sources/web/ crates/unicorn-core/src/sources/; grep -n "^##\|^|" .litespec/docs/fuentes.md | head -50
```

Hoy `run::rewrite` (`crates/unicorn-core/src/run/wrap.rs`) descarta la línea completa en cuanto encuentra un `;`, más de un `&&`, un `||` o un pipe que no sea `head`. Por eso esas cadenas corren sin Unicorn. Codex suele mandar un comando por llamada, así que el hook sí lo alcanza. Pedido del 7 de diciembre: «Sí, armá el spec», sobre la propuesta de reescribir la cadena por partes.

- Una cadena cuyas partes son todas lecturas, unidas por `;`, `&&` o un salto de línea, se reescribe parte por parte, con `unicorn` delante de cada lectura. Los separadores, los `cd DIR` y el texto entre comillas no cambian. El resultado del ejemplo es `cd "…" && unicorn ls … …; unicorn grep -n "^##\|^|" .litespec/docs/fuentes.md`.
- Cada parte admite lo mismo que hoy acepta una línea sola: un `| head -N` o `| Select-Object -First N` y un `2>/dev/null`, `2>&1` o `2>$null` al final, que se quitan.
- **Todo o nada.** Si alguna parte no es lectura (`cargo build && rg x`, `rg -q x && rm y`) o no se puede reescribir (`rg a | sort`), la línea queda intacta. El motivo es que `unicorn` sale con 0 aunque `rg`/`grep` no encuentren nada (`unicorn-cli/src/main.rs::main`). Por eso envolver una parte puede cambiar si corre el comando que sigue a su `&&`. Si todas las partes son lecturas, el único efecto es mostrar más salida.
- `||`, `&` (segundo plano), `<`, `>` y las partes vacías (`a;;b`, `; a`) dejan la línea intacta. Se admite un `;` final.

**Continuidad:** `extend` `run::rewrite` y el `pre-tool` de `unicorn-cli/src/hook.rs` para todos los agentes que reescriben comandos (Claude, Codex, Qwen, Qoder, Devin, Gemini). `preserve` las formas que ya se aceptan (`cd DIR && CMD`, un `| head`, stderr al final), las listas de nombres por shell, `wraps` como criterio de lectura y la guía de sesión (`run::guide`, `skills/unicorn/SKILL.md`), que sigue pidiendo un comando por llamada.
**Compatibilidad:** `not-applicable`. Solo cambia la salida del hook para líneas que hoy no se tocaban, y el formato de respuesta por agente no cambia.

## Antecedentes y límites

- `operators` ya ignora operadores entre comillas y escapados (`"^##\|^|"` no corta la línea). Las partes se obtienen con esas mismas posiciones, no con un parser nuevo.
- Fuera de alcance: los pipes a `tail`, `wc`, `sort` o `grep`, porque necesitan la salida cruda. También quedan fuera la negación con aviso para pedirle al agente que separe la cadena, que costaría un turno, y los cambios en la skill. Medir cuántas llamadas reales recupera el cambio queda opcional y pendiente. No requiere benchmarks.
- Cada parte reescrita usa su propio presupuesto de salida. Con N lecturas, la salida puede sumar hasta N presupuestos, igual que N llamadas separadas.
- Verificado en Apply: `unicorn ls a b` lista ambas carpetas, igual que `ls a b`.

## Paso único (inline) · Reescribir la cadena parte por parte · done

**Resultado.** Una línea de `Bash`, `PowerShell` o `exec` con varias lecturas encadenadas llega al agente con `unicorn` delante de cada una. Una cadena que contiene algo distinto de una lectura queda exactamente igual.

**Punto de partida.** `wrap.rs`: `rewrite` (entrada pública, la llama `hook.rs::pre_tool`), `split_cd`, `strip_head_pipe`, `strip_stderr`, `powershell_alias`, `wraps`, `operators`. Tests: `wrap.rs::tests::rewrite_keeps_cd_and_drops_limits_and_stderr` y, en `hook.rs::tests`, `compound_reads_keep_cd_and_drop_the_limit` y `what_is_not_a_simple_read_is_left_alone`.

**Tareas**

- [x] En `wrap.rs`, partir la línea por `;`, `&&` y salto de línea fuera de comillas. Hay que distinguir `&&` de `&` y `|` de `||`. Reescribir cada parte con la lógica actual de una línea (head, stderr, alias de PowerShell, `wraps`) y dejar cada `cd DIR`/`Set-Location DIR` sin cambios en cualquier posición. Si una parte falla, devolver `None`. Reemplazar `split_cd` y el rechazo de varios `&&` por esta división en lugar de sumar un camino paralelo.
- [x] Una línea con solo `cd` (sin lectura) sigue devolviendo `None`.
- [x] Ampliar los tests de `wrap.rs` con ejemplos que deben reescribirse y ejemplos que deben quedar intactos (ver Aceptación). Mover a "se reescribe" los casos de `what_is_not_a_simple_read_is_left_alone` que ahora se aceptan. Agregar en `hook.rs` un test de punta a punta con la línea del ejemplo.
- [x] Actualizar en `.litespec/docs/hook.md` la viñeta "Formas compuestas": qué cadenas se reescriben, la regla de todo o nada y su motivo (salida 0 de Unicorn).

**Aceptación** (bash salvo que se indique otra shell)

| Entrada | Salida |
|---|---|
| la línea del ejemplo | `cd "…" && unicorn ls … …; unicorn grep -n "^##\|^|" .litespec/docs/fuentes.md` |
| `rg a src; rg b docs` | `unicorn rg a src; unicorn rg b docs` |
| `cd a && rg x && cat b.rs 2>/dev/null` | `cd a && unicorn rg x && unicorn cat b.rs` |
| `rg a\nrg b` (salto de línea) | `unicorn rg a\nunicorn rg b` |
| `rg a; cd b && ls;` | `unicorn rg a; cd b && unicorn ls;` |
| PowerShell: `Get-Content a.txt; Select-String x b.txt \| Select-Object -First 5` | `unicorn Get-Content a.txt; unicorn Select-String x b.txt` |
| `cargo build && rg x`, `rg -q x && rm y`, `rg a; rg b \| sort`, `rg a \|\| rg b`, `rg a & rg b`, `rg a;; rg b`, `cd a && cd b` | sin cambios (`None`) |

**Comprobaciones requeridas.** Correr `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace`, y revisar el diff para confirmar que no quedan `split_cd` ni ramas muertas. Opcional, a cargo del usuario: reinstalar el hook y comprobar en Claude Code que una cadena como la del ejemplo muestra `unicorn` en el comando ejecutado.

**Ejecución.** Hecho el 2026-12-07.
- `wrap.rs`: `rewrite` recorre `split_chain` (partes y separadores, a partir de `operators`) y aplica `is_cd` o `read_part` a cada parte. `split_cd` se eliminó y no quedan referencias.
- Tests: la tabla de Aceptación está en `wrap.rs::tests::chains_of_reads_are_rewritten_part_by_part` y en `rewrite_leaves_other_compounds_alone`, más `\r\n`, `cd src; rg a` y `2>&1` por parte. El test de punta a punta es `hook.rs::tests::chains_of_reads_get_unicorn_in_each_part`.
- Comprobaciones: `cargo fmt --all --check` y `cargo clippy --workspace --all-targets -- -D warnings` sin avisos. `cargo test --workspace` pasa completo (core 459, cli 26 y el resto de los binarios en verde).
- Pendiente opcional, a cargo del usuario: reinstalar el hook y comprobarlo en Claude Code.

Docs: hook. `run::rewrite` reescribe cadenas de `&&`, `;` y saltos de línea parte por parte, con la regla de todo o nada porque `unicorn` sale con 0. Código: `wrap.rs::split_chain` y `read_part`.
