# 01 Corpus llama.cpp fijado

**Resultado:** cualquiera obtiene exactamente el mismo llama.cpp con `python bench/fetch.py`.

## Contrato

- `bench/corpus.json`: `{name: "llama.cpp", repo: "https://github.com/ggml-org/llama.cpp", commit: "<sha>", tag: "<bNNNN>"}`. El commit se fija una vez, el más reciente estable al implementar, y no se mueve: cambiarlo invalida las respuestas fijadas.
- `bench/fetch.py`:
  - hace `git init` + `fetch --depth 1 <sha>` + `checkout` en `bench/llama.cpp/`, que queda fuera de git;
  - verifica el sha y no hace nada si ya está;
  - imprime tamaño y cantidad de archivos;
  - **no** indexa; eso lo hace el runner, que informa el tiempo aparte.
- La descarga necesita el OK del usuario la primera vez en esta máquina (regla de memoria: preguntar antes de descargar). Indicar nombre, origen y tamaño aproximado.

## Tareas

- [x] Elegir el commit y anotar tag, sha y fecha. Anotar tamaño y archivos.
- [x] `fetch.py` multiplataforma (stdlib más `git`) y su texto de ayuda.
- [x] Prueba: borrar `bench/llama.cpp/`, correr `fetch.py` y obtener el mismo sha. Una segunda corrida no hace nada.

## Aceptación

- `git -C bench/llama.cpp rev-parse HEAD` == `corpus.json.commit`.
- `bench/llama.cpp/` no aparece en `git status`.

## Hecho (2026-11-30)

- Commit fijado: llama.cpp **v1.1.0**, la release estable más reciente, publicada el 2026-11-26. Es el commit `171527522610996f5f0acf12334e185156ca8f44` (build `b12774`). Tiene 4741 archivos y 195.3 MB. Datos en `bench/corpus.json`.
- `bench/fetch.py` hace `git init` + `fetch --depth 1 <sha>` + `checkout`, con `core.autocrlf=false` para que los números de línea sean los mismos en todo sistema. `--check` solo verifica. Si hay cambios locales, avisa.
- Descarga con OK del usuario (2026-11-30): "si descargar … asegurarse que en el gitignore esté ignorada la carpeta".

**Checks:**
- Primera corrida desde vacío: 26 s, sha correcto.
- Segunda corrida: "ya está", sin descargar.
- `git check-ignore bench/llama.cpp` → `.gitignore:4`.

Docs: benchmarks.md — corpus llama.cpp v1.1.0 (`1715275`), se obtiene con `python bench/fetch.py`; cambiar el commit invalida `questions.json`.
