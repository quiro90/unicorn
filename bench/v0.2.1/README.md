# Línea base de `unicorn-familiar-tools` (2026-12-01)

Paso 00 del spec [`unicorn-familiar-tools`](../../.litespec/archived/2612021401-unicorn-familiar-tools/spec.md): cómo responde la versión actual **antes** de tocar nada, para que el paso 08 compare contra algo fijo. Sin agentes: `bench/volume.py` corre las consultas directo.

- **Binario de referencia:** `bench/work/ref-0.1.3/unicorn.exe` (fuera de git), compilado de `b3e2cfb` sin embeddings. SHA-256 `8ef1a27ad8e0c026ff1ee105b6636aec7afe248c8ddfbcaeec1838e9c9bfcada`.
- **Consultas sin sesgo:** campo `blind` de [`bench/first-hit-unicorn.json`](../first-hit-unicorn.json). Las escribió Haiku sin acceso al repo, solo con la pregunta: una forma `rg` (patrón y flags) y una forma `--words`.
- **Primer acierto:** la evidencia está en uno de los 3 primeros resultados. En Unicorn, los `[n]`; en grep, los 3 primeros archivos en el orden de su salida. `located` dice si la evidencia está en algún lugar de la salida.

| Corpus | Consultas | Herramienta | Primer acierto | Evidencia en la salida | Caracteres (mediana) | CSV |
|---|---|---|---|---|---|---|
| llama.cpp | de los agentes (v0.1.2) | Unicorn `search` | 54/58 (93 %) | 56/62 | 1.176 | [base-llama-search.csv](base-llama-search.csv) |
| llama.cpp | Grep nativos de los agentes | rg | 62/68 | 65/68 | 654 | [base-llama-grep.csv](base-llama-grep.csv) |
| repo desconocido | de `unicorn-first-hit` | Unicorn `search` | 10/18 (56 %) | 12/20 | 1.090 | [base-unicorn-search.csv](base-unicorn-search.csv) |
| repo desconocido | de `unicorn-first-hit` (con sesgo) | rg | 10/18 | 13/18 | 346 | [base-unicorn-grep.csv](base-unicorn-grep.csv) |
| repo desconocido | **sin sesgo**, forma `words` | Unicorn `search "<words>"` | **4/9** | 4/10 | 1.913 | [base-unicorn-blind-search.csv](base-unicorn-blind-search.csv) |
| repo desconocido | **sin sesgo**, forma `rg` | rg | **2/9** | 6/9 | 4.936 | [base-unicorn-blind-grep.csv](base-unicorn-blind-grep.csv) |

Lectura:

- Con consultas sin sesgo, grep **encuentra** más (la evidencia está en la salida 6 de 9 veces), pero casi nunca arriba: 2 de 9 en los 3 primeros archivos, y con salidas de ~5.000 caracteres (hasta 250 líneas). Es justo el hueco del spec: la herramienta real trae los candidatos y Unicorn los ordena y recorta.
- El 72 % de grep en el repo desconocido venía en parte del sesgo: sus patrones los escribió alguien que conocía el repo.
- Web: el costo y los caracteres de w01–w03 con Sonnet ya están en [`../v0.1.3/first-hit-sonnet.csv`](../v0.1.3/first-hit-sonnet.csv); no se repite.

Reproducir:

```powershell
python bench/volume.py --suite bench/first-hit-unicorn.json --blind rg --grep --out bench/v0.2.1/base-unicorn-blind-grep.csv
python bench/volume.py --suite bench/first-hit-unicorn.json --blind search --unicorn bench/work/ref-0.1.3/unicorn.exe --out bench/v0.2.1/base-unicorn-blind-search.csv
```

Para la versión nueva, `--blind rg` (la forma `rg` delante de `unicorn`), `--blind rg-words` (con `--words`) y `--blind words` (solo `--words`).
