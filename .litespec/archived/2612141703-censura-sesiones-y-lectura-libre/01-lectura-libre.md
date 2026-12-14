# 01 Lectura libre de archivos locales

Estado: done · Requiere: —

## Resultado

`unicorn` deja de ocultar o bloquear archivos por nombre («sensibles») en búsquedas, listados, lectura directa y archivos comprimidos. `.git/` y `.unicorn/` siguen excluidos siempre, y `.gitignore` sigue aplicándose en recorridos amplios como hasta hoy.

## Cambios

- `crates/unicorn-core/src/walk.rs`:
  - Actualizar el comentario de cabecera del módulo (línea 2: quitar «exclusiones sensibles fijas»).
  - Eliminar la función `pub fn is_sensitive_file(name: &str) -> bool` (líneas 88–99).
  - En `Scan::accept` (líneas 408–410): eliminar el chequeo `if is_sensitive_file(...) { return None; }`.
  - En `expand` (línea 498): eliminar `.filter(|e| !is_sensitive_file(...))` para que archivos como `.env` o `.pem` dentro de comprimidos también se puedan listar/leer si se consultan.
  - Eliminar el test `sensitive_names` (líneas 736–755).
- `crates/unicorn-core/src/model.rs`:
  - Actualizar el comentario de `Query::hidden` (línea 134): de `".git, .unicorn y sensibles siempre fuera"` a `".git y .unicorn siempre fuera"`.
- Verificar que no quede ninguna referencia a `is_sensitive_file` en el workspace (nota: `tests/fixtures/syntax/real_walk.rs.fixture` es un fixture estático del parser de sintaxis y **no** debe modificarse).

## Tests

En `crates/unicorn-core/src/walk.rs`:
- **Lectura directa y listado de archivos antes bloqueados:** crear un directorio temporal con `.env`, `.env.local`, `.env.example`, `cert.pem`, `dev.key`, `id_rsa`, `credentials.json`, y un `.git/config` + `.unicorn/state`.
  - `walk_all` con `hidden: true` devuelve todos los archivos del workspace (`.env`, `.env.local`, `.env.example`, `cert.pem`, `dev.key`, `id_rsa`, `credentials.json`) y **nunca** devuelve nada dentro de `.git/` ni `.unicorn/`.
  - `walk_all` apuntando directamente a `root.join(".env")` (`root_is_file == true`) devuelve `.env`.
- **Respeto de `.gitignore`:** si el directorio tiene un `.gitignore` con `.env`, un recorrido amplio sobre la carpeta omite `.env`, mientras que abrir explícitamente `.env` o no ignorarlo permite leerlo.
- **Comprimidos:** un `.zip` que contiene `.env` y `app.key` expone ambos al expandir.

## Aceptación

- `is_sensitive_file` no existe en `crates/`.
- `unicorn cat .env`, `unicorn ls` y `unicorn rg` sobre un workspace con `.env`, `.pem`, `.key` o `credentials.json` pueden verlos y leerlos normalmente.
- `.git/` y `.unicorn/` siguen excluidos en todos los casos.
