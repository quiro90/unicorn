# Censura afinada en sesiones y lectura libre de archivos

Estado `done` · Archivada el 14 de diciembre de 2026 a pedido de la persona («perfecto, archiva los spec entonces»). Límites conocidos en [memoria.md](../../docs/memoria.md#qué-se-censura-redact).

## Objetivo

1. **Lectura y búsqueda activa sin censura ni exclusiones de archivos «sensibles».** Unicorn deja de ocultar `.env*`, claves, certificados o `credentials*` en `rg`, `cat`, `ls`, búsqueda de archivos y comprimidos. Lo que la IA o el usuario piden leer en su workspace, Unicorn lo devuelve (respetando `.gitignore`, `.git/` y `.unicorn/`).
2. **Censura precisa, tipada y de una sola pasada en Memoria de Sesiones.** Antes de enviar texto a cualquier LLM (local o cloud) y antes de persistir citas en `sessions.db`, `redact.rs` ofusca secretos técnicos, tarjetas (con vencimiento/CVV/PIN pegados), datos bancarios con checksum y secretos declarados por adyacencia inmediata, usando marcadores tipados en inglés (`<hidden ...>`), sin ventanas difusas largas que rompan GUIDs, hashes de Git o rutas.

Fuera de alcance:
- Censura en herramientas interactivas (`rg`, `cat`, `ls`, `web`, `curl`, etc.): lo que el usuario o su IA consultan en vivo queda intacto.
- Censura con LLM o segunda pasada sobre la salida del modelo: si un dato salió a un servidor cloud, reenviarlo o procesarlo de nuevo no lo remedia; toda la defensa ocurre **una sola vez en memoria antes de llamar al modelo**.
- Garantía infalible: un `.env` pegado con nombres de variable arbitrarios o una contraseña en texto llano sin comillas ni formato distinguible puede no detectarse. Se documenta explícitamente como protección *best-effort*.
- Reprocesar o migrar notas ya guardadas en `sessions.db`.

## Diagnóstico

| Dónde | Hoy | Problema |
|---|---|---|
| `walk.rs` (`is_sensitive_file`) | Excluye `.env`, `.env.*`, `.pem`, `.key`, `.p12`, `.pfx`, `.keystore`, `id_rsa*`, `id_ed25519*`, `credentials*` sin flag | Impide que la IA lea `.env`, `.env.example`, `.env.local` o configs de prueba incluso si los pide explícitamente con `unicorn cat .env` |
| `memory/sessions/redact.rs` | Reemplaza con `[secret]` solo PEM privado, ~11 prefijos de API key, JWT, `Bearer`, pass en URL y asignaciones básicas (`key\|token\|secret\|password\|passwd\|pwd`) | No cubre tarjetas de crédito/débito, vencimiento/CVV/PIN pegados, CBU/CVU/IBAN, `Basic`, connection strings, frases naturales con comillas (`mi clave es '...'`) ni secretos largos aleatorios sin prefijo |
| Marcador único `[secret]` | Usa el mismo texto para todo | Pierde contexto útil para la nota (no distingue una clave de una tarjeta o un certificado) |

## Decisiones

| Tema | Decisión |
|---|---|
| Exclusiones en `walk.rs` | Eliminar `is_sensitive_file` y sus llamadas en `Scan::accept` y `expand` (comprimidos). Quedan fijas solo `.git/` y `.unicorn/` |
| Frontera de censura | Exclusiva de Memoria de Sesiones (`ready.rs` y `eval.rs`), ejecutada **una sola vez** sobre cada intervención antes de calcular su huella (`identity`), armar bloques, enviar al LLM (local o cloud) o guardar en `sessions.db` |
| Idioma | El texto de conversaciones y notas conserva su idioma original; los marcadores de reemplazo van en inglés (`<hidden ...>`) conforme a `AGENTS.md` |
| Marcadores tipados | `<hidden pem>`, `<hidden key>`, `<hidden token>`, `<hidden password>`, `<hidden secret>`, `<hidden card>`, `<hidden data>` |
| Tarjetas + datos pegados | Número de 13–19 dígitos validado con **Luhn + prefijo IIN/BIN**. Además, en los ~40 caracteres inmediatamente posteriores a una tarjeta detectada (misma línea o siguiente), se tapan fechas `MM/YY` / `MM/YYYY` y códigos de 3–4 dígitos (CVV/PIN) como `<hidden card>` |
| Datos bancarios | **CBU/CVU** (22 dígitos con validación de sus 2 dígitos verificadores) e **IBAN** (`mod 97 == 1`) → `<hidden data>`. Al tener checksum propio, no dependen de palabras cercanas |
| Sin ventana difusa larga | **No** usar ventanas de 80–100 caracteres por palabra sensible (evita tapar GUIDs/hashes en frases como *"estuve poniendo el password y tiraba error el guid ab123..."*) |
| Adyacencia inmediata | Solo asignaciones directas (`=`, `:`) y frases naturales **inmediatamente adyacentes** al dato (`mi contraseña es '...'`, `el pin es 4829`) |
| Secretos largos sueltos | Solo si cumplen criterio estricto (≥ 32 chars, ≥ 3 clases de caracteres, alta entropía de Shannon) y se excluyen explícitamente rutas, URLs, UUIDs, hex puro (MD5/SHA-1/SHA-256) e identificadores `CamelCase`/`snake_case` |
| Dependencias | Sin crates nuevos: usar `regex` (ya presente en `unicorn-core`) y validadores puros en Rust (Luhn, IIN, CBU/CVU, IBAN, entropía). Recordar que `regex` en Rust no soporta lookaround |

## Orden de pasadas en `redact()`

Cada pasada corre sobre el resultado de la anterior, de lo más inequívoco a lo más general, para evitar colisiones (por ejemplo, que una regla genérica rompa un bloque PEM o que una tarjeta ya tapada vuelva a evaluarse):

1. **Bloques PEM / certificados** → `<hidden pem>`
2. **URLs con contraseña** (`scheme://user:pass@host`) → `scheme://user:<hidden password>@host`
3. **API keys / tokens con prefijo conocido, JWT, `Bearer`, `Basic`** → `<hidden key>` / `<hidden token>`
4. **Tarjetas (Luhn + IIN) + vencimiento/CVV/PIN en los ~40 chars siguientes + `cvv`/`cvc`/`cid` explícito** → `<hidden card>`
5. **CBU/CVU (checksum) e IBAN (`mod 97 == 1`)** → `<hidden data>`
6. **Connection strings (`Password=...;`, `AccountKey=...;`) y asignaciones estructuradas (`.env`, JSON, YAML, TOML)** → `<hidden secret>` / `<hidden password>` / `<hidden key>` / `<hidden token>`
7. **Frases naturales con adyacencia inmediata** (comillas/backticks/corchetes o token único con pinta de valor) → `<hidden password>` / `<hidden key>` / `<hidden card>` / `<hidden data>`
8. **Secretos largos sueltos de alta entropía** (regla estricta con exclusiones) → `<hidden data>`

Las pasadas posteriores **nunca** deben re-censurar un marcador `<hidden ...>` ya insertado.

## Continuidad

- `preserve` · `required`: exclusión fija de `.git/` y `.unicorn/` en `walk.rs`; respeto de `.gitignore`, binarios y límites de tamaño; punto único de censura en `ready.rs::censored` y `eval.rs`; comportamiento de `identity.rs` y deduplicación en relectura.
- `replace` · `approved`: eliminación de `is_sensitive_file` en `walk.rs`; reemplazo del marcador `[secret]` por marcadores tipados `<hidden ...>` en `redact.rs`.
- Sin migración de `sessions.db` ni cambios en `unicorn.toml`.

## Pasos

| Paso | Qué | Estado |
|---|---|---|
| [01](01-lectura-libre.md) | Eliminar `is_sensitive_file` de `walk.rs` y liberar lectura local | done |
| [02](02-censura-estructural.md) | Patrones estructurales en `redact.rs`: PEM, keys, tokens, URLs, tarjetas+CVV/PIN, CBU/CVU e IBAN | done |
| [03](03-censura-adyacencia-y-entropia.md) | Asignaciones, frases con adyacencia inmediata y regla estricta de alta entropía en `redact.rs` | done |
| [04](04-tests-y-docs.md) | Adaptar tests de sesiones, verificar suite completa y actualizar `cli.md` y `memoria.md` | done |

## Riesgos

- **Huella en relectura única tras actualizar:** un historial ya procesado con `[secret]` que se reescriba por completo calculará una huella distinta en el mensaje que ahora lleva `<hidden key>` (solo ese mensaje puede reenviarse una vez). Aceptable y sin impacto en datos existentes.
- **Falsos positivos en secretos largos sueltos (pasada 8):** un string base64 técnico de 32+ chars (ej. un hash SRI `sha384-...` o un blob base64 de test) podría taparse como `<hidden data>`. Mitigación: excluir prefijos `sha256-`/`sha384-`/`sha512-` y exigir ≥ 32 chars + ≥ 3 clases + entropía alta + no ser ruta/URL/UUID/hex/identificador.
- **Huella con las reglas nuevas:** un mensaje que ahora se censura distinto cambia de huella; si su historial se reescribe, puede reenviarse una vez.
- **Expectativa de seguridad:** los usuarios de Sesiones Cloud pueden asumir censura total si no se aclara el límite. Mitigación: explicitar en `memoria.md` que es *best-effort* y que los secretos sin formato reconocible pueden pasar.

## Ajustes al implementar

Donde esta tabla y los pasos difieren, vale la tabla.

| Tema | Quedó | Motivo |
|---|---|---|
| `.git/` y `.unicorn/` | No son fijas: son valores por defecto de `[search] exclude`, junto con `*.min.js`. Cambia lo que dicen Decisiones, Continuidad y el paso 01 | Una sola regla de rutas ocultas, que se configura entera |
| Pedido directo | Nombrar un archivo, carpeta o glob excluido lo muestra, y no hay avisos de lo oculto | La exclusión es para explorar, no para negar |
| Alcance | También `-- related:`, `-- often used with:`, comprimidos y `post-tool`; los patrones se anclan en la raíz del proyecto | El anexo nombraba archivos excluidos y desde una subcarpeta no valían |
| Archivos | `redact/`: un archivo por familia de pasadas, y `value.rs` con qué cuenta como secreto | Las asignaciones y las frases repetían el criterio con diferencias |
| Asignaciones | Se busca también dentro de lo que parecía un valor (`usá esto: API_KEY=…`) | Una etiqueta delante dejaba pasar la clave |
| Valor común | `password: perrito` se tapa; `token: necesario`, `token: String` y `max_tokens = 128000` no | Tapaba prosa, tipos y cantidades |
| Con espacio | `password hunter2222` y «la contraseña del server es …», solo con forma de clave | Es prosa: una palabra común no alcanza |
| PEM cortado | Se lleva solo las líneas de datos que lo siguen | Nombrar el encabezado en una frase borraba el resto del mensaje |
| Entropía | Cada pieza se juzga sola y tiene que alternar letras y números | Sobre los archivos de este repo tapaba unos 1.500 tramos de código y enlaces; ahora quedan 12 líneas, todas con secretos de ejemplo |

## Cierre

- **Verificado:** `cargo fmt`, `clippy` y 816 tests; `npm run check` y `build`; `gofmt`, `go vet` y `go test`. Solo en Windows.
- **Docs:** memoria.md, cli.md, hook.md, busqueda.md.
