# 09 · Capas de `unicorn.toml` sin repetir cada campo

**Resultado.** El `unicorn.toml` del proyecto gana sobre el del usuario clave por clave, igual que hoy, pero la fusión se hace sobre las tablas TOML antes de leerlas. Agregar una opción nueva deja de pedir tres copias del campo. `unicorn.toml` y `apis.toml` siguen separados (decisión del proyecto).

**Punto de partida.** [config/layer.rs](../../../crates/unicorn-core/src/config/layer.rs): cada campo aparece en su `Raw*`, en `Layer::over` (~65 líneas de `a.or(b)`) y en el `unwrap_or` de `Config::parse`.

**Decisiones.**
- Cada archivo se lee como `toml::Table` y se valida por separado contra `Layer` (así el error sigue diciendo si el archivo inválido es el del usuario o el del proyecto).
- `merge(user, project)`: por cada sección del proyecto, sus claves reemplazan las del usuario; el resto se conserva. Es lo mismo que hacía `over` (una lista como `search.exclude` se reemplaza entera).
- La tabla fusionada se convierte una vez en `Layer`. Se borra `Layer::over`.
- `[sessions]` y `[semantic]` siguen prohibidos en el archivo del proyecto (se mira la tabla).
- Los `Raw*` quedan: distinguen «no está» de «vale X» y rechazan claves desconocidas.

**Tareas**

- [x] `merge` y lectura por tabla en `Config::parse`; borrar `Layer::over`.
- [x] Test: el proyecto gana campo a campo y conserva lo demás del usuario; un error en el archivo del proyecto lo nombra.

**Comprobaciones (requeridas).** Los tests existentes de `config` pasan sin cambios (son la especificación de la fusión), más el test nuevo.

**Hecho (2026-12-07).** `merge` + `read_layer` en `config/layer.rs`; se borró `Layer::over` (~65 líneas). Los 16 tests de `config` pasan sin cambios, más `a_project_list_replaces_the_user_one_and_errors_name_their_file`.
Docs: cli — fusión por tablas, lista reemplazada entera, error con el nombre del archivo.
