# 03 — Web y documentos guiados por matching + refuerzos

## Objetivo

Separar la política de **web y documentos** de la de búsqueda/listados: entregar todo el contenido que realmente responde por matching/relevancia (sin recorte forzado a 700/930 tokens ni porcentaje arbitrario), acotar solo los elementos de refuerzo y aplicar el techo de seguridad indicativo (`output.max_tokens`) más la invariante `salida ≤ original`.

## Cambios

### 1. Lectura de archivos y documentos locales (`run/page.rs::content_plain`, `content_words`, `run/mod.rs`)

- **Sin `--words`** (`cat`, `head`, `tail`, `sed`, `ARCHIVO:A-B`, `ARCHIVO#nombre`, `.docx`/`.xlsx`/`.pptx`/ODF):
  - No corta en 930 tokens: entrega el texto limpio completo mientras no supere `output.max_tokens` (techo indicativo, corte limpio por línea).
  - Si supera `output.max_tokens`, corta limpio en la línea que completa el techo y sugiere `sed -n 'X,Yp' ARCHIVO (or --words ...)`; para documentos Markdown/Office largos, añade un índice breve de los encabezados restantes si caben en el pie.
- **Con `--words`** (`content_words`):
  - La selección de partes la guía la relevancia (partes relacionadas que superan el corte de relevancia, sin tope fijo de 700 tokens), con techo de seguridad indicativo `output.max_tokens`.
  - Las partes no seleccionadas (refuerzo) se listan en `-- low relevance:` como punteros cortos `ARCHIVO:A-B` acotados a un pie compacto.
  - Aplica `budget::keep_if_smaller`: si el resultado con cabeceras y extractos pesa más que el documento original, devuelve el original limpio (hasta `max_tokens`).

### 2. Web (`run/web/online.rs`, `distill/mod.rs`, `sources/answers.rs`)

- **Lectura de página (`web URL ["pregunta"]`, `curl`/`iwr` GET):**
  - Eliminar `page_budget` basado en `massive_budget` y `web.content_tokens`.
  - **Con pregunta:** `distill/` selecciona todos los bloques relevantes que superan `KNEE` (35 % del mejor), con `output.max_tokens` como techo de seguridad indicativo (corte limpio por bloque, sin truncar un bloque a la mitad).
  - **Sin pregunta:** si el Markdown limpio entra en `output.max_tokens`, se entrega entero; si supera `output.max_tokens`, `distill/` entrega el comienzo de cada sección + lo más central por TextRank hasta `max_tokens` y lista `-- other sections:`.
  - **`web URL#ancla`:** lee la sección entera (sin pregunta) o lo que responde dentro de ella (con pregunta), hasta `output.max_tokens`.
  - **Invariante `salida ≤ original`:** si la página limpia es corta (o el resultado destilado + pie pesa más que el Markdown limpio original), se entrega el Markdown limpio original.
- **Búsqueda web (`web "pregunta"`):**
  - **Refuerzos categorizados como hoy:** `web.top` (3) resultados con extracto y `web.suggestions` (5) en una línea; con API inteligente, `web.answer_top` (1) y `web.answer_suggestions` (4); pie en `web.footer_tokens` (50) con `-- other sections:`, `-- omitted:` y `-- related:`.
  - **Extractos de las páginas leídas:** cada página del `top` usa `distill/` guiado por `KNEE`, repartiendo el techo de seguridad (`output.max_tokens`, con prioridad para el primer resultado como hoy) para que páginas densas entreguen lo que realmente responde sin quedar amputadas en ~200 tokens, y sin rellenar si solo un párrafo responde.
  - Aplica `salida ≤ original` respecto al crudo de las páginas leídas.
- **Respuesta de API inteligente (`sources/answers.rs::cut`):**
  - Usa `web.answer_tokens` (defecto `1500`) como techo indicativo, cortando limpio al final de una oración, sin `massive_budget`.

### 3. Ajuste en `distill/mod.rs`

- Revisar el corte de bloques en `pick_with` / `fits_delivery` para que el techo `max_tokens` sea indicativo por bloque (no cortar un bloque a la mitad si ya pasó `KNEE`; simplemente dejar de sumar más bloques una vez alcanzado el techo) y asegurar que el tamaño de ventana de partición de párrafos largos no se dispare con `max_tokens = 5000` (fijar un tope razonable de ventana por párrafo, ej. ~300–400 tokens, independiente de `max_tokens`).

## Criterios de aceptación

1. `unicorn cat` de un archivo o `.docx` de 2.500 tokens sin `--words`: sale entero (sin cortarse en 930).
2. `unicorn cat` de un documento de 15.000 tokens sin `--words`: frena limpiamente cerca de `output.max_tokens` con aviso `sed -n` e índice de secciones restantes si es Markdown/Office.
3. `unicorn web URL "pregunta"` sobre una página de 6.000 tokens donde 2.200 tokens responden (sobre `KNEE`): entrega los ~2.200 tokens completos; si solo 250 tokens responden, entrega ~250.
4. `unicorn web URL` sobre una página corta de 400 tokens: entrega el texto limpio entero (nunca más pesado que el original).
5. `unicorn web "pregunta"` sigue categorizando `top`, `suggestions`, `answer_top`, `answer_suggestions` y pie, sin depender de `web.content_tokens` ni `massive_budget`.
6. Todos los tests de `distill/`, `run/web/` y `sources/` pasan en verde.
