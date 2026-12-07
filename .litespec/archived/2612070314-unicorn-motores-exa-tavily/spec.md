# Unicorn · Motores Tavily y Exa

Estado del cambio: **done** (2026-12-07). Explore confirmado el 2026-12-07. Implementación autorizada el 2026-12-07 («Sí, aplicalo»: pasos 01–03). Archivo autorizado el 2026-12-07 («archivalo, si hay fallos te aviso»).

**Cierre.** Los tres pasos están verificados: tareas hechas y suite completa en verde (Rust, Go y frontend). La documentación viva quedó en `.litespec/docs/fuentes.md` (tabla de motores, orden de la cadena, `apis.toml`) y en `instalador.md` (ids de las claves). Límite: la búsqueda con claves reales de Tavily y Exa queda a cargo del usuario; si falla, la corrección va en un spec nuevo.

## Objetivo

Sumar **Tavily** y **Exa** como motores de búsqueda con clave, igual que Brave Search y Perplexity Search: entran en la cadena de pago del WSM, se cargan desde el Manager y admiten URL propia en `apis.toml`. Con Brave, Tavily y Exa, un usuario puede buscar de sobra usando solo los cupos gratis mensuales, y si uno no responde (sin crédito, caído, key rechazada) la cadena pasa al siguiente.

## Acuerdo (Explore)

Charla del 2026-12-07:

- **Descartado:** SearXNG («falla, no es seguro» y pide instalar Python). Tampoco se suman buscadores que se lean por HTML sin clave: Bing, Mojeek y Startpage bloquean a los scripts.
- **Elegidos:** Tavily y Exa, por su cupo gratis mensual sin tarjeta. Son llamadas HTTP con clave, en Rust directo y sin instalar nada.
  - **Tavily:** junta resultados de otros buscadores en el momento y los ordena para un LLM. Da 1.000 créditos por mes.
  - **Exa:** tiene índice propio y busca por significado. Da unos 10 USD de crédito por mes.
- **Estilo:** «respetá las reglas y el estilo de las demás API (como Brave Search)». Van en el apartado de motores, no en el de API inteligentes.

## Decisiones compartidas

- **Mismo molde que `web/brave.rs` y `web/perplexity.rs`:** un `Spec` por motor en `sources/web/` con `paid: true`, `api: true`, su `Auth` y un `requests` + `parse` que devuelven `Hit`. No hace falta tocar nada más del núcleo: `keyed()`, `apis.toml` (sección con solo `url`), la salud, la key rechazada (401/403) y la `PaidChain` salen solos.
- **Orden de la cadena** (de a uno; el primero que trae resultados corta): **Brave → Tavily → Exa → Perplexity Search**. Primero los que tienen cupo gratis y al final Perplexity, que solo funciona con saldo. Es el orden de `SPECS` y también el de las tarjetas del Manager.
- **Lo mínimo de cada API**, para gastar un crédito por búsqueda y nada más:

  | | Tavily | Exa |
  |---|---|---|
  | Nombre (`name`, sección de `apis.toml`) | `tavily` | `exa` |
  | Id de la key | `UNICORN_KEY_TAVILY` | `UNICORN_KEY_EXA` |
  | Petición | `POST https://api.tavily.com/search` | `POST https://api.exa.ai/search` |
  | Autenticación | `Authorization: Bearer …` | `x-api-key: …` |
  | Cuerpo | `query`, `max_results` (tope 20), `search_depth: "basic"` (1 crédito; `advanced` cuesta 2 y la API puede subir sola a `advanced` si no se fija), `auto_parameters: false` | `query`, `numResults` (tope 10: el precio base cubre 10), `type: "lite"` (el más barato), `contents.highlights: true` |
  | Resultado | `results[]`: `title`, `url`, `content` → descripción | `results[]`: `title`, `url`; descripción: los `highlights` unidos (o vacía) |

- **No se usan** ni la respuesta redactada (`include_answer`, `/answer`) ni el contenido completo de la página (`include_raw_content`, `contents.text`). La respuesta ya la dan las API inteligentes y la página la lee nuestro lector. Así cada búsqueda cuesta lo mínimo.
- **Seguridad:** igual que los otros motores. La key va solo en la cabecera y no entra en la URL, la caché, la salud ni los mensajes.

## Continuidad

- `extend` `SPECS` (`sources/web/mod.rs`) con `tavily` y `exa`, y `reorder` la cadena de pago: Perplexity Search pasa al final. Es **breaking-approved**: cambia qué motor se prueba primero cuando hay varias claves.
- `extend` los proveedores del Manager (`installer/providers.go`) con dos tarjetas de la etapa de búsqueda. `preserve` la interfaz: la ventana ya es genérica (selector «Conexión» Oficial/Personalizada, Restablecer).
- `preserve` todo lo demás: sin clave, la búsqueda es la misma que hoy.

## Aceptación general

- Con la clave de Tavily o de Exa (tests contra un servidor local), `unicorn web` usa ese motor con su cabecera y su cuerpo, y lee sus resultados.
- La cadena prueba Brave → Tavily → Exa → Perplexity Search de a uno.
- `[tavily]` y `[exa]` en `apis.toml` aceptan solo `url`.
- El Manager muestra las dos tarjetas con su ayuda y su enlace para sacar la clave, y guarda la key con su id.
- Verificación global de `AGENTS.md` (cargo fmt/clippy/test, frontend check/build, gofmt/vet/test).

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| [01](01-motores-nucleo.md) | `web/tavily.rs` y `web/exa.rs` en la cadena de pago, con tests | — | done |
| [02](02-manager.md) | Tarjetas de Tavily y Exa en el Manager | 01 | done |
| [03](03-docs.md) | Documentación viva y README al día | 01–02 | done |

## Verificación (2026-12-07)

- `cargo clippy --workspace --all-targets -- -D warnings` limpio. `cargo fmt --all --check` sin diferencias. `cargo test --workspace --no-fail-fast`: CLI 26 + 9, núcleo 459, `syntax_snapshots` 1 y `web_sources` 23, todo ok.
- `installer`: `gofmt -l .` vacío, `go vet ./...` y `go test ./...` ok. `installer/frontend`: `npm run check` con 0 errores. La interfaz no cambió y los bindings tampoco.
- **Pendiente:** una búsqueda real con claves de Tavily y de Exa.

## Resultado de la aplicación

- Núcleo: `web/tavily.rs` y `web/exa.rs` (nuevos) y `SPECS` con el orden Brave → Tavily → Exa → Perplexity Search. Fixtures `tavily.json` y `exa.json`. Tests de petición y lectura de cada motor, del orden de la cadena registrada (de punta a punta, con `apis.toml`) y de las secciones `[tavily]`/`[exa]` (solo `url`).
- Manager: dos tarjetas en `providers.go`; `keys_test.go` con la lista nueva.
- Docs: `fuentes.md` (tabla, orden de la cadena, secciones de `apis.toml`), `instalador.md` (ids) y README es/en. `SKILL.md` sin cambios.
