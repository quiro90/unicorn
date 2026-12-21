# 01 · Archivar el kit anterior

Reemplazado en el paso 05: el kit anterior se borró del árbol y queda en el historial de Git (`bench/archive/`, commit `a5e8afe`).

Resultado: la entrada de bench distingue la suite actual y el archivo histórico. El histórico conserva scripts, prompts, documentación, resultados, fixtures y atributos versionados, con su organización interna.

- [x] Inventariar por separado archivos versionados, no versionados e ignorados bajo bench (incluidos llama.cpp, work, *.local.* y resultados personales). Revisar colisiones y cambios locales antes de mover. Reubicar únicamente contenido histórico versionado en bench/archive/ conservando contenido y procedencia. Mantener en sus ubicaciones los datos locales privados y los clones existentes, ignorados y fuera de ambas corridas nuevas. No descargar, recursar ni borrar esos repos.
- [x] Corregir referencias operativas por la nueva profundidad: localizar consumidores externos, scripts con rutas desde la raíz, enlaces vivos, atributos y reglas de exclusión. Conservar informes y CSV históricos como evidencia original, también cuando contienen rutas de la época. Documentar dónde encontrar corpus locales preexistentes si se consulta el histórico.
- [x] Dejar un índice breve en bench/README.md y actualizar la documentación viva en .litespec/docs/benchmarks.md y las referencias afectadas de AGENTS.md/README. El nuevo runner solo descubre su propio manifiesto.
- [x] Verificar inventario antes/después, enlaces de navegación y git check-ignore tanto para clones y privados preexistentes como para futuras salidas locales. Con una consulta testigo verificar que el corpus generado no entra en búsquedas del repo. Si un árbol externo tiene archivos privados o cambios locales, quedan en su lugar.

Aceptación: desde bench se llega a ambos README. Un CSV antiguo sigue siendo consultable y un resultado colocado en archive no aparece en el informe nuevo. El inventario permite comprobar que no se perdió ningún archivo.

## Verificación de Apply · 2026-12-08

Inventario inicial separado: 166 archivos versionados, ningún no versionado visible y grupos ignorados conservados (detalle privado en bench/archive/continuity.local.json). Inventario posterior: ningún original perdido; CSV e informes conservan sus bytes o una copia comprobada en preserved-originals cuando hubo ediciones concurrentes. Se corrigieron rutas de scripts, corpus, entradas y navegación; validación de enlaces sin rotos. git check-ignore confirma clones, privados y salidas nuevas; git check-attr conserva LF/CRLF de wrappers. Consulta testigo BENCH_OUTSIDE_261208_91fbd1 desde el checkout: sin resultados. Un CSV real de v0.1.2 se consulta con el report.py archivado. No se recorrieron ni trasladaron clones.
