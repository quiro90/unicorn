# 07 — Fragmentos estructurales (tree-sitter Rust/Dart/C#), líneas numeradas y referencias

Estado: done · Prerrequisitos: 06
Execution: medium | review: compatibilidad de gramáticas con `tree-sitter`; formato compact (contrato)

## Resultado

- En `.rs`, `.dart` y `.cs` los fragmentos pasan a ser unidades sintácticas (función, método, clase/struct/impl, enum) con símbolo cualificado, tipo y firma.
- Cada línea del contenido entregado lleva su número.
- Los fragmentos entregados se enlazan entre sí (`refs:[n]`).
- Se añade `--mode symbol`.
- Los demás lenguajes siguen con la heurística de `chunk.rs`, pero también reciben líneas numeradas.

## Decisiones

- **Crates:** `tree-sitter` + `tree-sitter-rust` + `tree-sitter-c-sharp` + `tree-sitter-dart` (decisión del usuario).
  - *Riesgo:* la gramática Dart es comunitaria. Si no compila con la versión elegida de `tree-sitter`, buscar una combinación de versiones compatible.
  - Si no existe ninguna, detenerse y avisar (sin vendorizar).
- **Fragmento:** el nodo de definición más interno que contiene la coincidencia.
  - Si supera `max_fragment_lines`, se baja a sus hijos (métodos).
  - Si sigue siendo largo, se recorta manteniendo la firma al inicio.
- **Símbolo:** cualificado, `Clase.metodo` en Dart/C# y `Tipo::fn` en Rust. La **firma** es la primera línea de la declaración, sin cuerpo y recortada a 100 caracteres.
- **Chunk de cabecera:** imports/using + constantes de nivel superior, como candidato propio. Corrige lo de 04: las constantes de `score.rs` no aparecían.
- **Tests:** además de la ruta, se reconocen por nodos: `#[cfg(test)]`/`#[test]` en Rust, `[Test]`/`[Fact]`/`[TestMethod]` en C# y `test(`/`group(`/`testWidgets(` en Dart.
- **Señal de coincidencia en el nombre:** un término que aparece en el nombre del símbolo o en su firma se marca (`Candidate`) para que 07b lo pondere. En 07 basta con exponerlo; no cambia el score.
- **`--mode symbol`:** compara los términos con los nombres de los símbolos (exacta > prefijo > tokens) y devuelve la definición.

## Contrato de salida (compact)

```
[1] packages/core/layer.dart:45-82 Layer.setOpacity (method) 0.92 [opacity,layer] refs:[2]
sig: void setOpacity(double v)
45 void setOpacity(double v) {
46   _opacity = v.clamp(0, 1);
```
- **Números de línea:** sin relleno, seguidos de un espacio. Se numera cada línea del contenido.
- **`sig:`:** solo cuando el fragmento se entrega sin contenido (refs), o cuando el contenido no empieza por la declaración.
- **`refs:[n]`:** el fragmento menciona un identificador que es el símbolo (nombre corto) de otro fragmento entregado n. Máximo 3 referencias.
- **JSON:** se añaden `signature: Option<String>`, `refs: Vec<usize>` (1-based) y `name_match: bool`. El campo `content` sigue sin números; los números son solo del formato compact.
- `schema_version` sigue en 1, porque solo se añaden campos.

## Tareas

- [x] Nuevo módulo `crates/unicorn-core/src/syntax.rs`: gramáticas y queries de definiciones por lenguaje. Patrón reutilizable: añadir un lenguaje = gramática + query.
- [x] Integración en `chunk_file`, con la heurística actual como fallback. Chunk de cabecera.
- [x] Detección de tests por nodos. Marca `name_match`.
- [x] Modo `symbol` en la CLI y en `retrieve`.
- [x] Render compact con números de línea, `sig:` y `refs:[n]` (las refs se calculan en `build_context` sobre los entregados).
- [x] Fixtures pequeños `.dart` y `.cs` en `tests/fixtures/basic/`, más tests de cada regla. Actualizar los tests y el snapshot afectados.
- [x] Ejecutar `unicorn eval` en fixtures y en puchiapp frente al baseline de 06 y registrar los resultados.

## Aceptación

- **Fixture Rust:** `search "set_opacity"` devuelve exactamente la función `set_opacity` (no el `impl` entero) con símbolo `Layer::set_opacity`, y la primera línea del contenido empieza con su número real.
- **Fixtures Dart y C#:** el método correcto, cualificado con su clase.
- **Repo de Unicorn:** `search "score formula constants" --path crates` incluye la cabecera de `score.rs` con `K1` y `B`.
- **Referencias:** un fragmento que llama a otro entregado muestra `refs:[n]`.
- ~~puchiapp: nDCG@10 ≥ baseline~~ → trasladado a 07b (ver revisión).

## Evidencia (07, executor)

- **Gramáticas:** `tree-sitter 0.27.2` + `tree-sitter-rust 0.24.2` + `tree-sitter-c-sharp 0.24.0` + `tree-sitter-dart 0.3.0` compilan juntas sin parches (la API de Dart es `tree_sitter_dart::LANGUAGE`). Sin vendorizar.
- **`syntax.rs`:** `outline(path, text)` -> `Outline { defs, headers }`. Un lenguaje = gramática + `classify_*` + entrada en `lang_for`. Cada `Def` lleva símbolo cualificado (`Tipo::fn` en Rust; `Clase.metodo` en Dart/C#), tipo (`fn`/`method`/`struct`/`impl`/`class`/`getter`/`constructor`/`property`...), firma (primera línea sin cuerpo, <= 100 caracteres), rango que incluye atributos/anotaciones y documentación, y `is_test` por nodos (`#[test]`, `#[cfg(test)]`, `[Test]`/`[Fact]`/`[TestMethod]`..., `main` con `test(`/`group(`/`testWidgets(` en Dart).
- **`chunk_file`** ahora recibe el texto y `max_fragment_lines`. Regla: la definición más interna que contiene la coincidencia; si cabe, entera; si es una hoja más larga que el tope, cabeza (firma al inicio) o ventana centrada en la coincidencia (entonces `sig:`). Para una coincidencia en el texto propio de un contenedor (clase/impl con hijos) se entrega solo el tramo contiguo que no pertenece a ningún hijo, para no solapar con los métodos. Cabecera: imports/using + constantes de nivel superior + comentarios contiguos, como candidato propio (`kind: header`); un nodo de cabecera de más de 12 líneas (tablas de traducciones) no entra. Coincidencias fuera de toda definición/cabecera, y lenguajes sin gramática, siguen con la heurística.
- **Modelo:** `Candidate`/`Fragment` +`signature`, `name_match` (y `refs` en `Fragment`); `Mode::Symbol`. `schema_version` sigue en 1. `name_match` solo se expone (no cambia el score).
- **Render compact:** cada línea del contenido lleva su número real (líneas vacías sin espacio final); `sig:` solo sin contenido o si el contenido empieza después de la declaración; `refs:[n]` (máx. 3) calculadas en `build_context` sobre los entregados (el contenido de uno menciona el nombre corto, >= 3 caracteres, del símbolo de otro).
- **`--mode symbol`:** exacta 1.0 > prefijo 0.8 > tokens 0.2-0.6, contra nombre corto y símbolo cualificado (normalizados sin separadores); devuelve la definición. Sin gramática usa las líneas de definición de la heurística.
- **Fixtures nuevos:** `tests/fixtures/basic/lib/viewport.dart` y `app/Mixer.cs` (vocabulario distinto a `layer`/`opacity` para no alterar las consultas existentes). Los tests de `map` pasan de 9/8 a 11/10 archivos.
- **Tests:** `cargo test --workspace` OK (core 49, cli 27); `cargo clippy --workspace --all-targets -- -D warnings` limpio. Nuevos: reglas de chunk Rust/Dart/C# (método, contenedor, hoja grande, cabecera, tests), modo symbol, refs, `sig:`, snapshot compact con números, y de integración `set_opacity` exacto (`Layer::set_opacity`, líneas 13-16), Dart `Viewport.setZoom`, C# `Mixer.SetGain`, refs `main -> setZoom`, cabecera de `score.rs`.
- **Tests/expectativas cambiadas:** `top1_is_set_opacity_with_coherent_range` pasa a `top1_is_exactly_the_set_opacity_function` (consulta `set_opacity`, símbolo `Layer::set_opacity`, kind `method`, rango 13-16 sin el `impl`). La consulta `layer opacity` ya no pone `set_opacity` de primero (queda `blend`, fragmento más corto con ambos términos): es efecto del score relativo, se ataca en 07b; se cubre con `layer_opacity_still_returns_set_opacity_among_results`. Snapshot de `context.rs` con líneas numeradas.
- **Aceptación repo Unicorn:** `search "score formula constants" --path crates` genera la cabecera de `score.rs` (líneas 1-9, con `K1` y `B`) como candidato #2, pero con score 0.25 queda bajo el `min-score` 0.33 y no se entrega con los valores por defecto (el test usa `--min-score 0`). Ajustar el corte/score es 07b.
- **Eval (release):**

| Conjunto | R@10 | MRR | nDCG@10 | tokens |
|---|---|---|---|---|
| fixtures-basic (8) | 1.00 | 1.00 | 1.00 | 111 (06: 108) |
| puchiapp, ocultos incluidos (06) | 0.75 | 0.57 | 0.58 | 1437 |
| **puchiapp, ocultos incluidos (07)** | **0.70** | **0.48** | **0.52** | **1351** |

  Por consulta: n1-n4 siguen en 1.00 (MRR y nDCG); c1 baja a R@10 0 (el relevante `SendToUserAsync` tiene comentarios en español y ahora no comparte ventana con la clase), c2 MRR 0.25, c3 0.17, c4 0.20; d1-d2 siguen sin acierto (idioma).
- **No se cumple** el criterio nDCG@10 >= 0.58 en puchiapp (0.52; R@10 0.70 < 0.75); los tokens sí (1351 <= 1437). Causa: el score no cambia en 07 y los fragmentos precisos (función/método) puntúan menos que las ventanas amplias de antes, mientras que las secciones Markdown mantienen su tamaño. Mejoras intermedias medidas: sumar el símbolo cualificado a los tokens del documento puntuado (no al contenido): nDCG 0.48 -> 0.52, MRR 0.42 -> 0.48; excluir de la cabecera nodos de >12 líneas. Probado y descartado: entregar el contenedor entero cuando cabe (nDCG 0.54) porque contradice la aceptación de método exacto en fixtures Dart/C#. Queda para 07b (`name_match` +0.15, ruido, cobertura IDF).
- `cargo fmt --all` aplicado sobre el workspace.

## Revisión (principal, 2026-11-28)

El criterio de ranking en puchiapp se traslada a 07b. Con el score relativo actual, los fragmentos exactos por función puntúan menos que las ventanas anchas de antes: nDCG@10 bajó de 0.58 a 0.52 y R@10 de 0.75 a 0.70; los tokens bajaron de 1437 a 1351. 07 tenía prohibido cambiar la fórmula, que es el alcance de 07b. 07b debe superar el baseline de 06 con 07 incluido. El criterio de cabecera de `score.rs` (candidato #2, score 0.25) también se cierra en 07b.
Verificación (principal): `cargo test --workspace` → 49 core + 27 integración; clippy limpio. `search "set_opacity"` sobre los fixtures → `Layer::set_opacity` 13-16 con líneas numeradas; README con `refs:[1]`.
Executed: executor; corrections: 0
Docs: syntax — `syntax.rs` (tree-sitter 0.27.2; rust 0.24.2, c-sharp 0.24.0, dart 0.3.0): fragmento = definición más interna, símbolo cualificado, firma y tests por nodos; compact numera las líneas; `refs:[n]` se calcula en build_context; `--mode symbol`.
