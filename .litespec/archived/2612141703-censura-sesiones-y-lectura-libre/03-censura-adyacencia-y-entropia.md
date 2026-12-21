# 03 Censura por adyacencia inmediata y alta entropía

Estado: done · Requiere: [02](02-censura-estructural.md)

## Resultado

`redact.rs` completa el pipeline con las pasadas 6, 7 y 8: asignaciones estructuradas, frases naturales con adyacencia inmediata (sin ventanas anchas) y secretos largos sueltos de alta entropía con protecciones estrictas contra falsos positivos.

## Cambios

En `crates/unicorn-core/src/memory/sessions/redact.rs` (a continuación de la pasada 5):

### Pasada 6 — Connection strings y asignaciones estructuradas (`.env`, JSON, YAML, TOML)
1. **Connection strings estilo clave=valor separadas por `;`:**
   - `(?i)\b(password|pwd|accountkey|sharedaccesskey|accesskey|secret|sig)(\s*=\s*)[^;\s"']{4,}` → `${1}${2}<hidden secret>` (o `<hidden password>` para `password`/`pwd`).
2. **Asignaciones de código y config:**
   - Aceptar claves opcionalmente entre comillas (JSON/YAML: `"apiKey": "..."`, `'db_password': '...'`, `OPENAI_API_KEY=...`, `client_secret = "..."`).
   - Nombres sensibles (case-insensitive, al final o como parte del identificador):
     - → `<hidden password>`: `password`, `passwd`, `pwd`, `passphrase`
     - → `<hidden key>`: `api_key`, `apikey`, `private_key`, `access_key`, `client_key`, `secret_key`, `signing_key`, `key` (evitando falsos positivos como `keyboard`, `monkey`, `primary_key`, `foreign_key`, `sort_key`, `cache_key`, `hotkey`, `key_name`, `key_id`: exigir que `key` esté al final de la palabra o precedido por `_`/`-`/camelCase y no esté en la lista corta de exclusiones técnicas `primary_key`, `foreign_key`, `sort_key`, `cache_key`, `public_key`, `key_id`, `key_name`).
     - → `<hidden token>`: `token`, `auth_token`, `access_token`, `refresh_token`, `id_token`, `session_token`, `bearer`
     - → `<hidden secret>`: `secret`, `credential`, `credentials`, `auth`, `cookie`, `dsn`, `webhook`, `pin`
   - **Exclusiones de valor (placeholders / no-secretos):** no censurar si el valor (sin comillas) es:
     - ya un marcador `<hidden ...>`
     - menor a 6 caracteres (salvo `pin`, que acepta 4+ dígitos)
     - booleano/nulo/placeholder obvio: `true`, `false`, `null`, `none`, `undefined`, `empty`, `changeme`, `placeholder`, `example`, `test`, `dummy`, `xxx...`, `***...`, `<...>`, `[...]`, `${...}`, `$VAR` (referencias a variables de entorno como `API_KEY=$MY_KEY` o `${SECRET}` no exponen ningún secreto).
     - una ruta de archivo evidente (`./...`, `/...`, `C:\...`, `~/...`) o URL sin contraseña (`http://...`, `https://...`).

### Pasada 7 — Frases naturales con adyacencia inmediata (sin ventana de 100 chars)
Solo aplica cuando la palabra sensible está **inmediatamente pegada** al valor (separada únicamente por conector mínimo opcional `es`, `is`, `era`, `was`, `=`, `:`, `->`, `=>` y espacios):

- **Palabras gatillo** (case-insensitive, palabra completa):
  - Password → `<hidden password>`: `contraseña`, `contrasena`, `password`, `passphrase`, `clave`
  - Key/Token → `<hidden key>` / `<hidden token>`: `api key`, `apikey`, `token`, `secreto`, `secret`
  - Card/PIN → `<hidden card>`: `tarjeta`, `pin`
  - Otros → `<hidden data>`: `cbu`, `cvu`, `credencial`

- **Dos formas permitidas inmediatamente después del gatillo + conector:**
  1. **Valor delimitado entre comillas, backticks o corchetes** (`"..."`, `'...'`, `` `...` ``, `[...]`, no vacío, hasta ~120 chars, sin saltos de línea):
     - Reemplazar el contenido interno conservando el prefijo y los delimitadores (o reemplazando con el marcador): ej. `mi contraseña es '123 papas fritas'` → `mi contraseña es '<hidden password>'`, `mi cvu es "0000123456"` → `mi cvu es "<hidden data>"`.
     - Ignorar si ya contiene `<hidden ...>` o si es un placeholder (`""`, `''`, `...`).
  2. **Token único inmediatamente siguiente sin comillas** (sin espacios):
     - Solo se tapa si el token **parece un valor secreto** y **no** una palabra común del lenguaje:
       - Para `pin`: 4 a 8 dígitos puros (`el pin es 4829` → `el pin es <hidden card>`).
       - Para el resto: longitud ≥ 6, **no** empieza con `<hidden`, **no** es URL/ruta, y cumple al menos uno de:
         - solo dígitos de longitud ≥ 6 (`mi cvu es 00001234567890`), o
         - contiene mezcla de letras + dígitos o símbolos (`mi clave es Ab3$x9!k`, `el token es xK9pQ2mZ8v`).
     - Esto garantiza que frases como *"el otro día estuve poniendo el password de mi servidor, y había un guid ab123..."* o *"la clave es usar SQLite"* **no tocan nada**, porque `"de"` / `"usar"` no cumplen criterio de valor y cualquier dato lejano no entra en esta pasada.

### Pasada 8 — Secretos largos sueltos de alta entropía (`<hidden data>`)
Para atrapar secretos aleatorios pegados sin prefijo conocido ni palabra cerca, **sin** romper código ni hashes:
- Examinar tokens aislados (delimitados por espacios o puntuación común) de **≥ 32 caracteres**.
- Reemplazar por `<hidden data>` **solo si cumple TODAS** las condiciones siguientes:
  1. No contiene ni forma parte de `<hidden ...>`.
  2. **No es ruta ni URL:** no contiene `/`, `\`, `://`, ni empieza por `http`, `file:`, `mailto:`.
  3. **No es hash SRI ni checksum etiquetado:** no empieza por `sha256-`, `sha384-`, `sha512-`, `md5-`.
  4. **No es UUID:** no matchea `^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$`.
  5. **No es hex puro** (`^[0-9a-fA-F]+$`): excluye commits SHA-1 (40), SHA-256 (64) y MD5 (32) sueltos.
  6. **No es identificador de código:**
     - No es `snake_case` ni `SCREAMING_SNAKE_CASE` ni `kebab-case` puramente alfabético (`^[A-Za-z_-]+$`).
     - No es `CamelCase` sin dígitos (`^[A-Za-z]+$`).
  7. **Contiene al menos 3 clases de caracteres** entre: minúsculas (`a-z`), mayúsculas (`A-Z`), dígitos (`0-9`) y símbolos base64/token (`+`, `/`, `_`, `-`, `=`, `$`, `!`, `@`, `#`, `%`).
  8. **Entropía de Shannon ≥ 4.0 bits/carácter** (calculada sobre los bytes del token; un string aleatorio base64/alfanumérico de 32+ chars suele superar 4.5 bits/char, mientras que texto repetitivo o nombres largos quedan por debajo).

## Tests

Tests unitarios en `redact.rs`:
- **Positivos:**
  - `.env` / JSON / YAML / TOML: `OPENAI_API_KEY=abc123def456`, `"apiKey": "secretVal123"`, `password: "hunter22"`, `client_secret = "xyz987654"`, `Server=x;Password=MiPass123!;Database=y`.
  - Frases con comillas: `mi contraseña es '123 papas fritas'` → `mi contraseña es '<hidden password>'`; `mi cvu es "000099998888"` → `mi cvu es "<hidden data>"`.
  - Frases sin comillas pegadas a valor: `mi clave es Ab3$x9!k` → `mi clave es <hidden password>`; `el pin es 4829` → `el pin es <hidden card>`.
  - Secreto suelto largo de alta entropía (ej. `9fK2mP8xQ4vL7nR1tW6yB3cD5eG0hJ8kM2pS4uV`) → `<hidden data>`.
- **Negativos críticos (NO deben taparse):**
  - Caso del usuario: `"el otro día estuve poniendo el password de mi servidor, y resulta que habia un guid que jodia y tiraba error no se porque es el guid 550e8400-e29b-41d4-a716-446655440000"` → **intacto**.
  - Frases normales con palabras sensibles: `"Decidimos usar la key del almacén seguro; el token se pide en el Manager."`, `"la clave es usar SQLite"`.
  - Variables de entorno sin valor literal: `API_KEY=$MY_API_KEY`, `SECRET=${VAULT_SECRET}`, `password: null`, `token: ""`, `api_key: "<tu_clave>"`.
  - Claves técnicas de esquema: `primary_key = "user_id_123456"`, `foreign_key: "orders_pk_99"`, `cache_key = "session_v2_abc"`.
  - Commit SHA-1 (`e3b0c44298fc1c149afbf4c8996fb92427ae41e4`) y SHA-256 (`e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`) sueltos → **intactos**.
  - UUID suelto (`550e8400-e29b-41d4-a716-446655440000`) → **intacto**.
  - Identificadores largos de código (`VeryLongFactoryBuilderImplementationName`, `SOME_VERY_LONG_CONFIGURATION_CONSTANT_NAME`) → **intactos**.
  - Rutas largas (`crates/unicorn-core/src/memory/sessions/redact.rs`, `C:\Users\Dev\Projects\unicorn\target\debug\unicorn.exe`) y URLs largas sin password → **intactas**.
  - Idempotencia: `redact(&redact(text)) == redact(text)` sobre todos los casos de prueba.

## Aceptación

- El caso del GUID tras mencionar «password» queda completamente intacto.
- Commit hashes, UUIDs, rutas, URLs y nombres largos de código no se censuran.
- `redact` es idempotente: pasar un texto dos veces produce exactamente el mismo resultado.
