# 05 · Medición mínima y documentación

**Recorrido actual.** El bench intensivo viene después, con todas las funciones de v0.4.3. Acá solo una medición barata para saber si la memoria sirve, sin agentes.

- [x] **Repetición offline** (`unicorn admin memory-eval`, oculto): explorar los historiales reales hasta una fecha de corte y, en cada búsqueda posterior del agente, calcular qué línea se habría mostrado. Métricas:
  - **acierto de la línea:** de las líneas mostradas, cuántas nombran un archivo que el agente abrió o editó en ese turno;
  - **búsquedas ahorradas:** cuántas veces el archivo correcto estaba en la línea antes de la 2.ª o 3.ª búsqueda del turno;
  - **ruido:** en qué fracción de las búsquedas aparece la línea.
  Con tres variantes: solo Git, solo uso, ambos. Los historiales reales no salen de la PC y los resultados guardan solo números.
- [x] Latencia (release: sugerencia p50 3,6 ms, p95 5,9 ms; hook ~85 ms, `Read` fuera): lectura en caliente (p50 y p95) con una base de tamaño real y con la base bloqueada; hook de `Read` en Windows.
- [ ] Variante de ranking (fuera de lo implementado): subir los archivos de búsqueda → archivo y comparar el primer acierto. Se adopta solo si gana sin pérdidas; si no, se anota y se descarta.
- [x] Verificación completa de `AGENTS.md` (Rust, frontend y Go).
- [x] Docs, en el mismo cambio: nota nueva `.litespec/docs/memoria.md` (almacenamiento, exploración, eventos, sugerencia, presupuesto, concurrencia); `cli.md` (línea `-- often used with:`, `[memory]` en `unicorn.toml`, comandos ocultos); `instalador.md` (pestaña Memorias); `index.md` (punto 27 y nota nueva); `AGENTS.md` (mapa: `memory/`). Resultados en `bench-dev/memoria.md`.

**Aceptación.** La medición fija los umbrales de la línea: si acierta poco, se sube el umbral para que aparezca menos (la memoria sigue activa). El cambio cierra con los números escritos.

**Verificación (2026-12-04).** `admin memory-eval --days 7` sobre los historiales reales: ambas fuentes, línea en el 13,9 % de 273 turnos, 63,2 % de acierto, 14 ahorradas; solo Git, 2,2 % y 1 de 6. Se deja activa con los umbrales del paso 03. La variante de ranking no se midió. Docs: `memoria.md` (nueva), `cli.md`, `instalador.md`, `index.md`, `AGENTS.md` y `bench-dev/memoria.md`.
