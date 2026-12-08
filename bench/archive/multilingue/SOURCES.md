# Corpus de unicorn-multilingue

Textos reales para medir el motor léxico en varios idiomas. No se versionan: `fetch.py` los baja
en una revisión fija y los deja en `bench/work/multilingue/` (`pages/` en HTML, `docs/` en texto).

- **Origen:** Wikipedia, artículos "Hash table" y "Compiler" en japonés, chino, coreano, tailandés,
  árabe, hindi, italiano, alemán, ruso, español e inglés. Títulos y revisiones (`oldid`) en
  `sources.json`; la URL de cada uno es `https://<idioma>.wikipedia.org/w/index.php?oldid=<revid>`.
- **Licencia:** CC BY-SA 4.0 (texto de Wikipedia, autores en el historial de cada artículo).
  Se usan solo como datos de medición, sin redistribuirlos.
- **Bajados:** 2026-12-04, con `python bench/archive/multilingue/fetch.py --pin`.
- **Casos difíciles:** `fixtures/` los escribió Claude para este cambio (sin fuente externa):
  límite `東京都`/`京都`, código con comentarios en japonés, partículas coreanas, virama en hindi y un
  documento mixto español-japonés.
