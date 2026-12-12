# 06 · Leer hilos nativos de Zed

**Resultado.** Las conversaciones del agente nativo de Zed se consultan por proyecto. Requiere de 02 el origen «sesión dentro de una base».

Los hilos se guardan como JSON comprimido con Zstandard o como JSON plano, y el proyecto no tiene descompresor Zstandard.

**Dependencia confirmada por el usuario** el 11 de diciembre de 2026: `ruzstd` 0.9.1 o posterior, solo en `unicorn-core`, con `default-features = false` y `features = ["std"]`.

| | `ruzstd` 0.9.1 | `zstd` 0.14.5 |
|---|---|---|
| Implementación | Rust puro | Biblioteca C oficial, compilada con `cc` |
| Paquetes nuevos | 1, sin dependencias con esa configuración | 3 (`zstd`, `zstd-safe`, `zstd-sys`) |
| Descarga | 107 KB | 950 KB |
| Licencia | MIT | BSD-3-Clause y BSD-2-Clause |

Solo hace falta descomprimir y los hilos son pocos, así que la mayor velocidad de la versión en C no justifica su peso. El mínimo 0.9.1 es obligatorio: las versiones anteriores permiten que un archivo pequeño agote la memoria ([RUSTSEC-2026-0344](https://rustsec.org/advisories/RUSTSEC-2026-0344.html)). Sin la función `hash` no se verifica la suma opcional del formato; un contenido dañado que pase se rechaza al interpretar el JSON. Datos de crates.io del 11 de diciembre de 2026. Sin medir: tamaño añadido al binario y velocidad con hilos reales.

## Tareas

- [x] Resolver `threads/threads.db` en el directorio de datos de cada plataforma, incluidos `%LOCALAPPDATA%/Zed/` y `~/.local/share/zed/`. Confirmar la ruta de macOS. [Persistencia de Zed](https://github.com/zed-industries/zed/blob/main/crates/agent/src/db.rs) y [ubicación en Windows](https://github.com/zed-industries/zed/issues/63864).
- [x] Leer hilos nativos según `data_type`, con límite de tamaño descomprimido y de memoria. Leer en flujo con `StreamingDecoder` y cortar al superar el límite, sin confiar en el tamaño que declara el archivo. Comprobar la versión del contenido.
- [x] Omitir los hilos con `parent_id`, que son subagentes, los que no tienen una única carpeta atribuible y las proyecciones de la barra lateral sin cuerpo.
- [x] Detectar la reescritura del hilo completo en cada guardado y filtrar por identidad de mensaje.
- [x] Documentar formatos, plataformas probadas y límites en `.litespec/docs/memoria.md` e `index.md`.

## Verificación requerida

- [x] Aplicar la matriz del índice. Probar hilo comprimido, plano, truncado, por encima del límite, de versión desconocida, con varias raíces y con `parent_id`. El fallo queda limitado al hilo afectado.
- [x] Hilo con un turno nuevo después de la primera pasada: solo se extrae ese turno.

**Evidencia** (12 de diciembre de 2026, Windows, datos sintéticos según el código de Zed). `ruzstd` 0.9.1 descargado con autorización del usuario. Tope de 64 MB por hilo. Rutas de los tres sistemas tomadas del código. Zed no guarda la fecha de cada mensaje: las notas quedan sin fecha. Pruebas `readers::zstd` y `a_bad_zed_thread…`. Pasan. Pendiente de medir: tamaño añadido al binario.

**Docs:** `memoria.md`: formatos, límites y falta de fecha.
