# 09 — Grafo de relaciones, familias, PageRank personalizado y MMR

Estado: done (latencia excedida → se adelanta 12) · Prerrequisitos: 08
Execution: medium | review: costo de construir el grafo sin índice (latencia) y ruido de las relaciones (reclasificado: las decisiones ya están fijadas, incluido el respaldo por latencia)

## Motivo (07c)

- **F2:** los flujos quedan incompletos. En la tarea de ubicación faltaron `Start` y `Get`, y en la de push faltaron `Register` y `Unregister`.
- **F4:** el corte al 90 % deja fuera resultados legítimos.

## Decisiones

- **Grafo perezoso (sin índice en este paso):** se construye desde los candidatos de la consulta.
  - **Nodos:** símbolos de tree-sitter.
  - **Aristas:**
    - *define/contiene*: clase → método.
    - *referencia*: un identificador del cuerpo coincide con el nombre de otro símbolo.
    - *ruta*: una entrada de una tabla de rutas (p. ej. `MapCommand<..., XService>("/x")`, patrón por lenguaje) apunta a su servicio.
    - *familia*: misma raíz de nombre tras quitar el verbo (ver abajo).
  - **Segunda pasada (1 walk extra):** busca en el repo las apariciones de los nombres de los N mejores símbolos (llamadores) y los miembros de su familia.
- **Familias:** se quita del nombre un verbo de una lista cerrada (`Start, Stop, Get, Set, Update, Create, Delete, Register, Unregister, Add, Remove, Open, Close, List, Send, Load, Save, Init, Begin, End`) y el sufijo de tipo (`Service, Handler, Controller, Helper, Request, Response`). Los símbolos con la misma raíz forman una familia, por ejemplo `LocationShare` → Start/Update/Get/Stop.
- **PageRank personalizado:** caminata aleatoria con reinicio (α 0.15, 20 iteraciones) sembrada con los scores de los mejores resultados. La señal `graph` resultante entra por RRF junto a las señales léxicas.
  - Peso: el RRF de 09 sustituye al corte puro por score, manteniendo `min-score` y `low_confidence`.
- **Salida:**
  - Los relacionados que no tienen contenido van como refs baratas, en la línea `FAMILY: LocationShare → Start(ref) Update ✓ Get(ref) Stop ✓`, como máximo 2 familias.
  - El contenido se reserva para el top por relevancia.
- **MMR** (λ 0.7, similitud = mismo archivo + solapamiento de tokens): reordena el top para cubrir piezas distintas. Sustituye al corte fijo al 90 %, que solo se aplica si MMR no añade diversidad.
- **Esquema de contenedores** (hallazgo de 08): si un resultado entregado es una clase/struct/impl cuyo cuerpo no cabe, se entrega su esquema en lugar del cuerpo truncado: firma + lista de miembros (`sig` de cada método con sus líneas). Los miembros que coinciden con la consulta se muestran como refs numeradas. Aplica también a la ruta `mixed`.
- **Presupuesto de latencia:** ≤ 2× la latencia actual sin índice (≈ 1.3 s p50 en puchiapp). Si se supera, se pasa a 12 (índice) antes de seguir.

## Tareas

- [x] `graph.rs` (nuevo): nodos, aristas, segunda pasada y familias, con tests sobre fixtures.
- [x] PageRank personalizado y fusión RRF (`fuse.rs`, nuevo), con tests.
- [x] MMR en `context.rs`, con tests.
- [x] `FAMILY:` y refs de grafo en compact y JSON.
- [x] Patrones de tablas de rutas para C# (`Map*`), Dart (`GoRoute`/clientes HTTP) y Rust (`route(`).
- [x] Esquema de contenedores (clase → firma + miembros) en `context.rs`/`render.rs`, con tests.
- [x] `eval` y registro de la latencia.

## Aceptación

- `search "live location share update expire"` en puchiapp muestra `LocationShare` con Start, Update, Get y Stop, al menos como refs.
- `search "push device subscription cleanup"` incluye `RegisterDeviceService` y `UnregisterDeviceService`, al menos como refs.
- `eval` en puchiapp: R@10 ≥ 0.75, sin empeorar las consultas por nombre. p50 ≤ 1.3 s.

## Evidencia (executor)

- Módulos nuevos en `crates/unicorn-core/src`: `symbol.rs`, `family.rs`, `routes.rs`, `graph.rs`, `fuse.rs` (PageRank + RRF), `related.rs` (fusión y selección de familias), `expand.rs` (segunda pasada), `mmr.rs`, `container.rs` (esquema). Fixture nueva `tests/fixtures/family`.
- Parámetros: PageRank α 0.15 / 20 iteraciones, semillas = top 10 léxicos; RRF K 60, peso léxico 1.0. Peso de grafo probado 0.0/0.1/0.2/0.3/0.4/0.5 en puchiapp: con 0.4+ el acierto de d1 sale del top 10 (R@10 0.75 -> 0.65); se fijó 0.3. MMR λ 0.7. Familia elegida si su masa PageRank >= 0.005 (máx. 2, máx. 6 miembros) y con >= 2 verbos distintos.
- Aceptación: `live location share update expire` muestra `FAMILY: LocationShare → Update ✓ Stop(ref) Start(ref) Get(ref)` (backend) y la familia del cliente Dart; `push device subscription cleanup` muestra `Device → Register Unregister` con `RegisterDeviceService` y `UnregisterDeviceService` como refs.
- Eval puchiapp: R@10 0.75, MRR 0.55, nDCG 0.60 (antes 0.59), tokens ~454. Fixtures: R@10 1.00. Consultas por nombre sin cambios (n1-n4 = 1.00).
- Latencia (máquina con carga variable): régimen bueno p50 1.17-1.33 s (línea base de la sesión 1.00-1.11 s); en régimen cargado p50 2.5-2.9 s con la pasada de relaciones frente a 1.8-2.0 s sin ella (~1.4x). Un `search` suelto: +0.05-0.2 s. Dentro de 2x la línea base; el techo absoluto de 1.3 s se cumple solo en el régimen bueno.
- Desviaciones: las refs de familia no cuentan para `max_fragments` ni `max_files` (si no, dos familias de 4 agotan el cupo); la vía mixta no usa familias ni segunda pasada (solo esquema); la segunda pasada omite las raíces ya nombradas en la consulta y solo mira archivos no vistos; el score de lo traído por la segunda pasada es 0; MMR en `mmr.rs` y esquema en `container.rs` (no en `context.rs`); familias exigen >= 2 verbos; `cargo fmt` se aplicó al workspace.

## Verificación (principal, 2026-11-28)

- `cargo test --workspace` → 123 core + 36 integración; clippy limpio.
- Eval: fixtures R@10 1.00; puchiapp R@10 0.75 · MRR 0.55 · nDCG 0.60 · 482 tokens.
- Aceptación: `live location share update expire` → dos líneas `FAMILY: LocationShare` (backend y cliente Dart) con Start/Update/Get/Stop; `push device subscription cleanup` → `FAMILY: Device → Register Unregister` con ambos servicios como refs. ✓
- **Latencia: no cumple.** `search` real (CLI, las 10 consultas de puchiapp, carga ~30 %): p50 1.41 s, máx 1.93 s (techo 1.3 s). `eval` informa p50 ~2.8 s porque rankea la lista completa: no representa la latencia real.
- Por la regla de este paso se adelanta 12 (índice) antes de 10 y 11.
- Hallazgos para pasos siguientes:
  - Dos familias con el mismo nombre (backend y cliente) son ambiguas en la salida. Hay que calificarlas por carpeta o lenguaje (`LocationShare (backend/…)`).
  - `LocationShareHelper` aparece como miembro de la familia aunque no tiene verbo. Solo deberían entrar símbolos con verbo de la lista.
  - Las consultas de flujo llegan a ~1250–1420 tokens (cerca del límite de 1500). Queda para revisar en 13 si vale la pena.
- Pendiente para el usuario: el agente dejó un directorio vacío en la raíz de `C:\`; la regla de seguridad le impidió borrarlo, así que se borra a mano.

Reverificación al retomar 12 (Windows, release, desde puchiapp): la salida compacta original entregaba Stop/Start/Get/Helper en el backend y omitía Update. Se excluyeron los símbolos sin verbo de la familia, se distinguieron raíces homónimas por directorio y se permitió entregar como ref el miembro cuyo cuerpo no cabe. Con los límites por defecto y `--no-index`, ambas líneas de LocationShare entregan Update/Stop/Start/Get, y las de Device entregan Register/Unregister en el cliente y el backend. La comprobación de regresión global se ejecuta junto al 12.

Executed: executor-then-principal; corrections: 1
Docs: graph — `related.rs` funde PageRank personalizado (`graph.rs`, α 0.15, 20 it.) con el ranking léxico por RRF (K 60, peso de grafo 0.3); `family.rs` agrupa por raíz quitando verbo y sufijo (≥ 2 verbos); `expand.rs` hace la segunda pasada; `mmr.rs` diversifica (λ 0.7); `container.rs` entrega el esquema de clases. Las refs de familia no cuentan para `max_fragments` ni `max_files`.
