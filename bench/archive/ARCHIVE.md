# Archivo histórico

Se trasladaron únicamente los 166 archivos versionados del kit anterior. [inventory.json](inventory.json) registra las rutas originales y SHA-256 anteriores al traslado. Los CSV y los informes de mediciones conservan su contenido original, incluidas las rutas que reflejan aquella corrida.

Durante Apply aparecieron ediciones concurrentes en cuatro notas de `v0.1.2/`: Opus, Sonnet, MiniMax y propuestas de Sonnet. Se conservaron esas ediciones en su lugar; los bytes originales, comprobados contra el inventario, están además en [preserved-originals/v0.1.2/](preserved-originals/v0.1.2/). No se sobrescribió el trabajo concurrente.

Los scripts y las guías de entrada se ajustaron por la nueva profundidad. Desde la raíz se invocan como `python bench/archive/run.py ...`, `python bench/archive/report.py ARCHIVO.csv` o `python bench/archive/fetch.py --check`. La skill está en `skills/unicorn/SKILL.md` del repo. No ejecutar descargas ni benchmarks largos sin autorización.

Los datos locales no se trasladaron ni se recorrieron: el corpus principal sigue en `bench/llama.cpp/`, los trabajos en `bench/work/`, y los resultados privados de blink/multilingue en sus carpetas originales de `bench/`. Los scripts buscan corpus y trabajos en esas rutas; la lectura de un resultado privado se hace por su ruta explícita. Los resultados nuevos que escriba el kit archivado quedan bajo `archive/` y fuera de Git según `.gitignore`.

La suite [general](../general/README.md) no importa scripts, corpus, fixtures ni resultados de este archivo. Su informe solo consulta los intentos de su propia corrida.
