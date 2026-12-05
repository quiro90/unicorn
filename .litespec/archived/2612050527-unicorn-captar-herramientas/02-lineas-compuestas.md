# 02 Líneas compuestas

**Resultado:** el hook de terminal también reescribe las formas compuestas más comunes en los agentes, que hoy se escapan porque `has_operator` (`run/wrap.rs`) rechaza cualquier `|`, `&`, `;`, `<` o `>`. Vale para todos los agentes con hook de terminal.

## Qué se acepta (y solo esto)

| Entrada | Salida | Por qué |
|---|---|---|
| `cd DIR && CMD` | `cd DIR && unicorn CMD` | se conserva el `cd`: en Claude la carpeta queda para la próxima llamada |
| `CMD \| head -N` / `\| head -n N` | `unicorn CMD` | Unicorn ya limita por tokens |
| `CMD \| Select-Object -First N` (PowerShell) | `unicorn CMD` | ídem |
| `CMD 2>/dev/null`, `CMD 2>&1`, `CMD 2>$null` | `unicorn CMD` | Unicorn maneja los errores de la herramienta |

- Se pueden combinar (`cd d && rg x 2>/dev/null | head -20`), pero solo en ese orden: `cd` al principio, la redirección de errores y después el pipe al final.
- **`CMD` tiene que pasar `wraps` por sí solo.** Cualquier otra cosa sigue sin tocarse:
  - `| tail`, `| wc`, `| sort`, `| grep`
  - `>` a un archivo
  - `;`, `||`, varios `&&`
  - `cat f | grep x`
- `| tail -N` no se acepta: cambia qué parte se ve.
- `DIR` sin operadores ni sustituciones (mismo chequeo de comillas que `has_operator`).

## Diseño

- New: en `wrap.rs`, una función pura `rewrite(line, shell) -> Option<String>` que separa prefijo `cd`, núcleo y sufijos permitidos; aplica `wraps` al núcleo y devuelve la línea final con `unicorn` delante del núcleo.
- `hook.rs::pre_tool` usa `rewrite` en lugar de `wraps` + `format!`, sin cambiar la salida por agente.
- `unicorn` es la variable `unicorn_command()` (ruta o `unicorn` del PATH), como hoy.

## Tareas

- [x] `rewrite` en `crates/unicorn-core/src/run/wrap.rs`, con tests: cada forma de la tabla, sus combinaciones y los casos que no se tocan (lista de arriba).
- [x] `crates/unicorn-cli/src/hook.rs`: usar `rewrite`; test con un evento de Claude, uno de Codex y uno de Gemini.
- [x] Docs: `.litespec/docs/hook.md` («Lectura simple»: las formas compuestas aceptadas).

## Aceptación

- `cd src && rg -n decode | head -20` (bash) → `cd src && unicorn rg -n decode`.
- `Get-Content a.rs | Select-Object -First 50` (PowerShell) → `unicorn Get-Content a.rs`.
- `rg x | sort` y `rg x > out.txt` → sin salida del hook.

## Hecho

- `run::rewrite(line, shell, unicorn)` reemplaza a `wraps` como API pública (`wraps` queda privado en `wrap.rs`); `operators()` da las posiciones de operadores fuera de comillas.
- `head` solo en `Posix`/`Unknown`; `Select-Object -First` solo en `PowerShell`/`Unknown`.
- Checks (2026-12-05): `cargo test -p unicorn-core --lib wrap` (7 ok) y `cargo test -p unicorn-cli hook` (9 ok).

Docs: hook — formas compuestas aceptadas por `run::rewrite` (cd conservado; head/Select-Object y stderr quitados; el resto no se toca).
