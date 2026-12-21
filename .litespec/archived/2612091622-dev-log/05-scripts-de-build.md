# 05 · Flags de diagnóstico en los scripts de build

Estado: **done**. Requiere: 01 (features `dev-log` en core y cli; `dev-pace` ya existe).

## Resultado

`./unicorn_build.ps1 --debug` (o `./unicorn_build.sh --debug`) compila el núcleo con `dev-log`, y el Manager lo embebe si no se pasa `--core`. `--dev-log` y `--dev-pace` activan cada feature por separado. Un paquete de release nunca lleva instrumentación.

## Estado actual (citado)

- `unicorn_build.ps1`: `Read-Options` (regex `^--?x$`), `Build-Core` (`cargo build --release --locked -p unicorn-cli`, sin features), `Test-Rust`, `Show-Summary` y el texto de `$help`.
- `unicorn_build.sh`: `read_options` (`--x | -x`), `build_core`, `test_rust`, `summary` y `usage`.
- `.github/workflows/release.yml:97`: `unicorn_build.ps1 --version … --package` (sin flags de diagnóstico; no cambia).

## Decisiones locales

- Flags: `--dev-log`, `--dev-pace` y `--debug` (= `dev-log`). Se combinan entre sí y se arma una sola lista de features (sin repetir) para `cargo build`.
- `--package` con cualquiera de ellas: `Stop-Build`/`stop` antes de compilar, igual que hoy `--core` con `--package`.
- `--test` corre además clippy y test con `--features dev-log,dev-pace`, para que el código condicional no se rompa sin que nadie lo note. `test-loopback` no se ofrece como flag (solo pruebas).
- Las features se pasan solo a `build`. clippy y test usan siempre las dos variantes, para que la verificación no dependa de los flags.
- `Show-Summary`/`summary`: con features, un aviso visible del tipo «binario de diagnóstico (dev-log): no distribuir», y si se compiló el Manager, que lo embebe.
- Los dos scripts quedan equivalentes: mismos flags, textos y orden.

## Tareas

- [x] `unicorn_build.ps1`: opciones, lista de features en `Build-Core`, segunda pasada en `Test-Rust`, aviso en el resumen, ayuda y ejemplos (`--core --debug`), con la codificación actual del archivo.
- [x] `unicorn_build.sh`: lo mismo (compatible con bash 3.2).
- [x] Docs: `AGENTS.md` › Verificar (los flags nuevos y la excepción de seguridad: `dev-log` registra comandos y entradas completas, solo en compilaciones de prueba); `benchmarks.md` › Features (cómo compilar cada una con los scripts).

## Aceptación

- Requeridos (usuario o agente, cada uno tarda minutos):
  - `./unicorn_build.ps1 --core --debug`: `out/unicorn.exe --version` termina en `+dev-log`.
  - `./unicorn_build.ps1 --core`: sin sufijo, y `out/unicorn.exe` no contiene `dev.jsonl`.
  - `./unicorn_build.ps1 --debug --package`: error sin compilar.
  - `./unicorn_build.sh --help` y `--core --debug` en Git Bash.
- Opcional: `./unicorn_build.ps1 --core --test` (corre las dos variantes de clippy y test).

## Resultados

- Los dos scripts: `--debug` y `--dev-log` → `dev-log`; `--dev-pace` → `dev-pace`; ayuda en una sección «Diagnóstico» y un ejemplo `--core --debug`. `--package` con cualquiera falla antes de compilar. `Build-Core`/`build_core` pasan `--features` solo si hay, y el título lo dice (`unicorn (release + dev-log)`). `Test-Rust`/`test_rust`: clippy y test sin features y con `unicorn-cli/dev-log,unicorn-cli/dev-pace`. Resumen: «AVISO: binario de diagnóstico (…): no distribuir.», más «Unicorn Manager lo embebe.» sin `--core`.
- Bash 3.2: sin arreglos vacíos (`set -u`): `${features:+--features "$features"}`.
- `unicorn_build.ps1` está en Windows-1252 sin BOM (su cabecera dice «con BOM»): se editó respetando esa codificación. El parser de PowerShell 5.1 no da errores.
- Verificado (agente): `--core --debug` → `unicorn 0.5.10+dev-log` y `dev.jsonl` aparece en el binario. `--core` → `unicorn 0.5.10`, sin `dev.jsonl` ni `lexical_only` en el binario (mismo tamaño en MB). `--debug --package` y `--dev-pace --package` → error y salida 1 en los dos scripts. `./unicorn_build.sh --help` y `--core --debug` en Git Bash: ok.
- De punta a punta con el binario `--debug` y `UNICORN_HOME` temporal: `hook pre-tool` con `rg` deja `start → input → decision(rewrite) → output → end`; con «no json», `decision(pass, NoEvent)`.
- Ya existía, fuera de alcance: `check_target_size` (bash) corta el script si un archivo de `target/` desaparece mientras `du` lo recorre (`set -e`). Pasó una vez con otro cargo corriendo; en el segundo intento, ok.

Docs: AGENTS.md › Verificar (flags de diagnóstico, `--test` con las dos variantes, `dev_log!` como único punto) y › Seguridad (excepción de `dev-log`); benchmarks.md (cómo compilar cada feature con los scripts).
