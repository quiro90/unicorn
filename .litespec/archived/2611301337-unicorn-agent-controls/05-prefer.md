# 05 Preferir una ruta (`--prefer`)

**Estado:** done (2026-11-30).

**Resultado:** cuando la IA sospecha dónde está algo, lo sube en el orden sin tirar lo demás (a diferencia de `--path`/`--include`, que restringen).

- `--prefer GLOB` (repetible o con coma, mismas formas de ruta que el paso 01): multiplica el score de los candidatos que coinciden por un factor fijo (nuevo, constante `PREFER_BOOST`; empezar en 1.5 y fijarlo midiendo) antes de MMR (`context.rs`) y de las semillas del grafo (`related.rs`).
- Nunca quita candidatos ni cambia `min_score` de los demás. `FILTER: prefer src/state/`.
- Interfaz que usa el paso 06: una función que recibe los candidatos rankeados y un conjunto de rutas preferidas y devuelve el orden ajustado (nuevo).

## Tareas

- [x] Boost por glob, con la normalización de rutas del paso 01.
- [x] CLI y MCP.
- [x] Tests: un candidato de la ruta preferida con score algo menor pasa adelante; los demás siguen apareciendo.
- [x] Medir en A: preguntas donde la primera búsqueda ya mostró el directorio correcto como ref; fijar `PREFER_BOOST`.
- [x] README EN/ES y `cli.md`.

## Aceptación

- Se conserva si en A sube decisivas de ref a visible sin perder otras; si un factor no alcanza sin desordenar, se descarta.

## Implementado

- `walk.rs::Prefer` (mismas formas de ruta que el paso 01, normalizado contra la primera `--path`; fuera → error). `Frag::preferred` (`matched_path_or_any_parents` sobre la ruta relativa). En `retrieve.rs::rank`: `score *= PREFER_BOOST` con tope en `mejor sin boost + PREFER_MARGIN` (0.01).
- **Ajuste encontrado al probar:** sin el tope, el preferido quedaba muy arriba y `CUT: score-gap` (relativo al mejor) se llevaba a los demás, lo que rompe "nunca quita". Con el tope pasa adelante sin mover el corte.
- **Interfaz para el paso 06:** el boost vive en `rank` sobre `Frag::preferred`; `--near` puede marcar `preferred` (o un flag análogo) para los fragmentos conectados y reusar el mismo tope.
- CLI `--prefer`, MCP `prefer`. `FILTER: prefer: /state/`; JSON `filters.prefer`.

## Verificación

- `search.rs::prefer_moves_a_path_up_without_dropping_the_rest` (el de `ui/` pasa primero y el de `state/` sigue). Suite, fmt y clippy (también `--no-default-features`) en verde; A-base sin flags idéntica.
- A-controles: factor medido en 1.25, 1.5 y 2.0. Con 2.0 (fijado), frente a la consulta sin flag:
  - q03 natural absent|absent → visible|visible; q05 natural absent → visible; q10 natural ref → visible y code absent → visible.
  - q03/q05/q07 natural y code sin cambios salvo q07 code: absent|visible → ref|ref (la decisiva visible pasa a ref y la otra de absent a ref). Pasa con todos los factores: preferir un directorio amplio (`packages/pixan_core/lib/src/`) sube muchos archivos.
  - 1.25: solo q10 natural sube; q07 code pierde su visible. 1.5: sube q03/q05/q10 natural; q07 code a ref|absent.
- **Decisión:** se conserva con 2.0 (4 decisivas suben a visible). El caso q07 (directorio amplio) se habla con el usuario en el paso 08; la guía puede decir "un directorio acotado".

Docs: cli.md (`--prefer`, boost con tope); README EN/ES.
