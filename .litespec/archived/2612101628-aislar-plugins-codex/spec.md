# Aislamiento de plugins de Codex en el benchmark

Estado `done`. Archivado el 2026-12-11 tras verificar el código. Explore confirmado por el pedido explícito de incorporar al runner la desactivación de plugins en ambos perfiles de Codex. Implementación autorizada para ese alcance.

Continuidad `extend`, compatibilidad `required` para la CLI del benchmark, el login aislado y las comprobaciones del corpus y las instrucciones. Las nuevas corridas deben funcionar con perfiles que conserven una caché antigua.

## Paso único · Configurar y auditar el perfil · `done`

- [x] En `bench/general/profiles.py`, desactivar los plugins y su catálogo remoto en el TOML que usa cada variante. La auditoría admite archivos en la caché de plugins solo si ambas opciones están explícitamente desactivadas.
- [x] Agregar una prueba de regresión en `bench/general/test_general.py` y anotar la regla en `.litespec/docs/benchmarks.md`.

Aceptación. El preflight de ambas variantes genera `plugins = false` y `remote_plugin = false`. Una skill residual dentro de la caché pasa la auditoría con ambas opciones desactivadas, vuelve a marcarse si alguna se activa y se siguen detectando las skills fuera de la caché. Ejecutar la suite local del benchmark sin modelo.

Verificación. `python -X utf8 -m unittest discover -s bench/general -q` pasó las 29 pruebas con el directorio público temporal previsto en Windows. El preflight real de F1 (`2026-12-10_19-24-22Z_codex_gpt-6.2-sol_eebb_lf3`) validó ambas variantes. `codex features list` confirmó ambos valores efectivos en `false` para cada perfil.

Docs: `benchmarks.md` describe las dos opciones desactivadas y el alcance de la auditoría de la caché residual.
