# 02 Censura estructural en memoria de sesiones

Estado: done · Requiere: —

## Resultado

`crates/unicorn-core/src/memory/sessions/redact.rs` implementa los marcadores tipados y las pasadas estructurales de alta precisión (pasadas 1 a 5 del `spec.md`), con validadores puros en Rust para tarjetas (Luhn + IIN + vencimiento/CVV/PIN posterior), CBU/CVU e IBAN.

## Cambios

En `crates/unicorn-core/src/memory/sessions/redact.rs` (o submódulo privado bajo `sessions/redact/` si supera ~250–300 líneas, manteniendo la firma pública `pub fn redact(text: &str) -> String`):

### Marcadores
Definir constantes claras en inglés:
- `MASK_PEM = "<hidden pem>"`
- `MASK_KEY = "<hidden key>"`
- `MASK_TOKEN = "<hidden token>"`
- `MASK_PASSWORD = "<hidden password>"`
- `MASK_SECRET = "<hidden secret>"`
- `MASK_CARD = "<hidden card>"`
- `MASK_DATA = "<hidden data>"`

### Pasada 1 — PEM y certificados (`<hidden pem>`)
- Regex para bloques completos o truncados:
  `-----BEGIN [A-Z0-9 ]*(?:PRIVATE KEY|CERTIFICATE|PGP PRIVATE KEY BLOCK)-----[\s\S]*?(?:-----END [A-Z0-9 ]*(?:PRIVATE KEY|CERTIFICATE|PGP PRIVATE KEY BLOCK)-----|\z)`
- Cubre RSA, EC, OPENSSH, DSA, ENCRYPTED PRIVATE KEY, CERTIFICATE y PGP PRIVATE KEY BLOCK.

### Pasada 2 — Contraseña en URL (`<hidden password>`)
- `(\b[A-Za-z][A-Za-z0-9+.-]*://[^\s/:@]*:)[^\s/]+@` → `${1}<hidden password>@`.
- Respeta URLs sin contraseña (`http://localhost:8080/ruta`, `https://a.dev/x?u=a@b`).

### Pasada 3 — API keys, tokens con prefijo conocido, JWT, `Bearer` y `Basic`
- **Claves con prefijo (`<hidden key>`):**
  - OpenAI / Anthropic: `\bsk-[A-Za-z0-9_-]{16,}`
  - Stripe: `\b(?:sk|rk|pk)_(?:live|test)_[A-Za-z0-9]{16,}` (al menos `sk_live_`, `rk_live_`, `sk_test_`; decidir incluir `pk_live_` solo si se quiere tapar publishable keys, preferiblemente solo `sk_live_`, `rk_live_`, `whsec_`) → incluir `\b(?:sk|rk)_(?:live|test)_[A-Za-z0-9]{16,}` y `\bwhsec_[A-Za-z0-9]{16,}`.
  - GitHub: `\bgh[pousr]_[A-Za-z0-9]{20,}`, `\bgithub_pat_[A-Za-z0-9_]{20,}`
  - GitLab: `\bglpat-[A-Za-z0-9_-]{16,}`
  - Slack: `\bxox[abprs]-[A-Za-z0-9-]{10,}`
  - AWS: `\b(?:AKIA|ASIA)[0-9A-Z]{16}\b`
  - Google: `\bAIza[0-9A-Za-z_-]{35}`
  - Hugging Face / Groq / NVIDIA: `\bhf_[A-Za-z0-9]{20,}`, `\bgsk_[A-Za-z0-9]{20,}`, `\bnvapi-[A-Za-z0-9_-]{20,}`
  - SendGrid / npm / PyPI / Telegram bot: `\bSG\.[A-Za-z0-9_-]{16,}\.[A-Za-z0-9_-]{16,}`, `\bnpm_[A-Za-z0-9]{20,}`, `\bpypi-[A-Za-z0-9_-]{20,}`
- **JWT (`<hidden token>`):**
  - `\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]+`
- **Headers `Bearer` y `Basic`:**
  - `(?i)\b(bearer\s+)[A-Za-z0-9._~+/=-]{16,}` → `${1}<hidden token>`
  - `(?i)\b(basic\s+)[A-Za-z0-9+/=]{12,}` → `${1}<hidden key>`

### Pasada 4 — Tarjetas de crédito/débito y datos pegados (`<hidden card>`)
Implementar con función en Rust (no solo regex, ya que `regex` no tiene lookaround):
1. **Candidato a tarjeta:** buscar secuencias delimitadas (el carácter previo y siguiente, si existen, no son alfanuméricos ni `_`) de dígitos con separadores simples opcionales (` ` o `-`, nunca doble separador ni mezclado con letras), cuya cantidad de dígitos esté entre **13 y 19**.
2. **Validación estricta:**
   - **Algoritmo de Luhn** válido.
   - **Prefijo IIN/BIN conocido** y largo compatible:
     - Visa: empieza con `4`, largo 13, 16 o 19.
     - Mastercard: `51`–`55` o `2221`–`2720`, largo 16.
     - Amex: `34` o `37`, largo 15.
     - Discover: `6011`, `65`, `644`–`649`, largo 16 o 19.
     - Diners Club: `300`–`305`, `36`, `38`, largo 14 o 16.
     - JCB: `3528`–`3589`, largo 16.
   - Reemplazar el número por `<hidden card>`.
3. **Proximidad inmediata post-tarjeta (ajuste clave):**
   - Por cada tarjeta reemplazada, inspeccionar la cola inmediata de hasta **40 caracteres** después del fin de la tarjeta (permitiendo a lo sumo un salto de línea `\n` y deteniéndose si aparece otra oración larga o línea en blanco `\n\n`).
   - Dentro de esa cola inmediata, reemplazar por `<hidden card>`:
     - Fechas de vencimiento: `\b(?:0[1-9]|1[0-2])\s*/\s*(?:\d{2}|20\d{2})\b` (ej. `08/28`, `12/2027`).
     - Códigos cortos de 3 o 4 dígitos aislados (no pegados a letras ni parte de una fecha/año ya descartada ni precedidos por `$`/`€`/`USD` o seguidos por `px`/`ms`/`kb`/`mb`): ej. `4532-1234-5678-9012 08/28 456` → `<hidden card> <hidden card> <hidden card>`, o `4532 1234 5678 9012 pin 1234` → `<hidden card> pin <hidden card>`.
4. **CVV/CVC/CID explícito en cualquier lugar del texto:**
   - `(?i)\b(cvv2?|cvc2?|cid|security[_ ]?code)(\s*(?:[:=]|es|is)\s*)["']?\d{3,4}["']?\b` → `${1}${2}<hidden card>`.

### Pasada 5 — Datos bancarios con checksum (`<hidden data>`)
1. **CBU / CVU (Argentina):**
   - Secuencia delimitada de exactamente **22 dígitos** (no pegada a dígitos/letras).
   - Validar los dos dígitos verificadores oficiales:
     - Bloque 1 (posiciones 0..7, dígito verificador en 7): pesos `[7, 1, 3, 9, 7, 1, 3]`, dígito = `(10 - (suma % 10)) % 10`.
     - Bloque 2 (posiciones 8..21, dígito verificador en 21): pesos `[3, 9, 7, 1, 3, 9, 7, 1, 3, 9, 7, 1, 3]`, dígito = `(10 - (suma % 10)) % 10`.
   - Si ambos pasan → reemplazar por `<hidden data>`.
2. **IBAN:**
   - Secuencia delimitada `[A-Z]{2}\d{2}(?:[ ]?[A-Z0-9]){11,30}` (sin espacios, largo total entre 15 y 34).
   - Validar checksum ISO 13616: mover los primeros 4 caracteres al final, convertir `A..Z` → `10..35`, calcular el resto módulo `97` por acumulación de dígitos y verificar `rem == 1`.
   - Si pasa → reemplazar por `<hidden data>`.

## Tests

Tests unitarios en `redact.rs` cubriendo:
- **Positivos:**
  - Bloque RSA / OPENSSH / CERTIFICATE / PGP completo y truncado → `<hidden pem>`.
  - `sk-ant-...`, `sk_live_...`, `whsec_...`, `ghp_...`, `github_pat_...`, `glpat-...`, `xoxb-...`, `AKIA...`, `ASIA...`, `AIza...`, `hf_...`, `gsk_...`, `nvapi-...`, `SG....`, `npm_...`, `pypi-...` → `<hidden key>`.
  - JWT → `<hidden token>`; `Authorization: Bearer ...` → `Authorization: Bearer <hidden token>`; `Authorization: Basic ...` → `Authorization: Basic <hidden key>`.
  - `postgres://app:p@ss:w0rd@db.local:5432/x` → `postgres://app:<hidden password>@db.local:5432/x`.
  - Tarjetas válidas (Visa 16, Visa 13, Mastercard `51..` y `2221..`, Amex 15) con guiones, con espacios y pegadas → `<hidden card>`.
  - Tarjeta + vencimiento + CVV/PIN inmediatamente detrás (`4111-1111-1111-1111 08/28 456`, tarjeta + `\n` + `pin 1234`, tarjeta + `vto 12/2029 cod 789`) → todos tapados como `<hidden card>`.
  - `cvv: 123`, `CVC=4567`, `cvv es 999` sueltos → conserva etiqueta y tapa número como `<hidden card>`.
  - CBU/CVU argentino válido (22 dígitos con ambos verificadores correctos) → `<hidden data>`.
  - IBAN válido (ej. `DE89 3704 0044 0532 0130 00` o `ES9121000418450200051332`) → `<hidden data>`.
- **Negativos (no deben taparse):**
  - Número de 16 dígitos que falla Luhn (`4111-1111-1111-1112`).
  - Número de 16 dígitos que pasa Luhn pero no tiene prefijo IIN de tarjeta (ej. `1234567890123452`).
  - Timestamp en milisegundos (`1734185400000`) o puerto/número corto (`puerto 8080`, `status 200`, `12/2026`) **sin** tarjeta delante.
  - Número de 22 dígitos con dígito verificador de CBU inválido.
  - String que empieza con `DE89...` con checksum IBAN inválido.
  - URLs sin contraseña (`http://localhost:8080/ruta`, `https://a.dev/x?u=a@b`).

## Aceptación

- Todas las pasadas estructurales (1 a 5) funcionan en orden, sin re-censurar marcadores `<hidden ...>` previos.
- Ningún número de prueba que falle Luhn/IIN, CBU checksum o IBAN mod 97 es modificado.
