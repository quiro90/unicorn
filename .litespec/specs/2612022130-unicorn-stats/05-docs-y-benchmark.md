# 05 Documentación y benchmark comparativo

**Estado:** en curso: docs hechas; falta el benchmark comparativo del usuario.

**Resultado:** la documentación describe las stats y el benchmark confirma que no empeoró el rendimiento.

## Tareas

- [x] `docs/cli.md`: `unicorn admin stats`, `--all`, `--reset`, `UNICORN_STATS=0`, qué se guarda y qué no.
- [x] Strikes por proyecto y por similitud: en `docs/cli.md` (`docs/busqueda.md` no los nombra).
- [x] `README.md` y `README.ES.md`: una línea sobre las stats locales.
- [ ] Benchmark del usuario repetido con la misma configuración que el de referencia (paso 00); anotar ambos en `docs/bench-dev/`.

## Aceptación

- README, docs y ayuda de `admin` describen lo mismo.
- El tiempo por consulta del benchmark no empeora de forma apreciable (lo decide el usuario con los dos resultados).

## Hecho

- `README.md`, `README.ES.md` (`admin stats`, `[ui] language`, párrafo de stats locales), `.litespec/docs/cli.md` (strikes por proyecto y similitud, `[ui]`, estadísticas y vista), `.litespec/docs/instalador.md` (`[ui] language`), `.litespec/docs/index.md` (punto 17). `docs/busqueda.md` no nombra los strikes: sin cambios.
- Falta: el benchmark del usuario. La línea de base es el commit `0968040` (main antes de este spec); para medir sin stats, `UNICORN_STATS=0`.
