# 04 Manager, documentación y medición

Estado: done · Requiere: 01, 02, 03

## Manager

En Avanzado › Memoria de sesiones (`Advanced.svelte`), reemplazar `recall.topics` y `recall.tokens`:

| Clave | Español | Inglés | Ayuda |
|---|---|---|---|
| `recall.points` | Puntos principales | Main points | Cuántos puntos completos devuelve como máximo `unicorn recall`, elegidos por relevancia y agrupados por tema |
| `recall.extracts` | Temas secundarios | Secondary topics | Cuántos temas más menciona con un extracto breve. 0 = ninguno |

La ayuda de `memory.recent_secs` menciona que también evita repetir puntos de `recall`.

## Documentación

- `memoria.md`: guardado, correcciones, puntaje, salida de `recall` y memoria corta.
- `cli.md` (claves de `unicorn.toml`), `instalador.md` (Avanzado) y `estado.md` (`recent.json` guarda también ids de puntos).
- `README.md` y `SKILL.md`: revisar si describen la salida. La skill sigue por debajo de 450 tokens, con su copia de `installer/payload/` igual.

## Medición

Sin LLM ni red, antes y después del cambio:

1. `python bench/general/check_recall.py --work-root RUTA_EXTERNA`. El caso M2 exige que «exportación» no devuelva `JSON`, pero esa línea está en Delta, otro proyecto que también responde. Anotar primero si hoy pasa. Si falla solo por eso, el control debe pedir que Faro salga primero y Delta marcado con `project:`.
2. Las consultas de la [calibración anterior](../2612101358-recall-y-web/01-recall-calibracion.md): las del fixture, más una lista nueva sobre una **copia** de la memoria real, fuera del repo. La lista anterior de la copia real no se conservó. En los resultados van solo números.

Por consulta: si el punto esperado sale entre los principales, si sale como extracto o si no sale; cuántas ajenas devuelven algo; y los tokens de la respuesta.

## Aceptación

- Ninguna consulta que hoy encuentra el punto esperado deja de encontrarlo.
- Tokens, mediana y máximo, anotados en `memoria.md`. Si el máximo resulta alto, se decide con el usuario: no se agrega un techo sin consultar.
- Verificación completa: `./unicorn_build.ps1 --test`.
