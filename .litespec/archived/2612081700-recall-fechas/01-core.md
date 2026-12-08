# 01 — Período en el núcleo (`memory/sessions/recall.rs`)

- `Query` suma `since: Option<String>` y `until: Option<String>`: límites ISO 8601 en UTC ya resueltos por la CLI (desde incluido, hasta excluido). El núcleo no parsea fechas relativas ni conoce los flags.
- `text: Option<&str>`: sin texto, el modo por fecha. Al menos uno de los tres viene definido (lo garantiza la CLI; el núcleo lo trata como error de uso si no).
- Filtro: al juntar las líneas candidatas, `n.at >= since` y `n.at < until` en el SQL. Como `at` es ISO en UTC con el mismo formato, la comparación de texto ordena bien; las notas con `at` vacío quedan afuera cuando hay período.
- Con texto: sin otros cambios. Puntaje, umbral, `LINES_PER_TOPIC`, presupuesto e índice operan sobre las líneas que pasaron el filtro.
- Sin texto: cada tema con líneas en la ventana se ordena por su línea más nueva. En detalle, hasta `[recall] topics`, con sus líneas más nuevas (hasta 5) con `render`; el resto con `index`. El presupuesto y el techo de `massive_*` son los mismos de hoy.
- Ventana vacía: `no session notes between <since> and <until>` (con `…` en la punta que falte).
- `log_shown` sin cambios.

Tests, con base temporal y `now` fijo:
- con consulta, una línea fuera de la ventana no aparece y no aporta puntaje a su tema;
- un tema con todas sus líneas fuera de la ventana no aparece, ni siquiera en el índice;
- sin consulta, los temas salen del más reciente al más viejo y solo con líneas de la ventana;
- una nota sin fecha queda afuera con período y adentro sin él;
- los límites: `since` incluido y `until` excluido;
- con `--history`, una línea `(replaced)` de la ventana se muestra.
