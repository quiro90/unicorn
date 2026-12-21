# 02 — Registro de carpetas compartidas

- `skillTarget` guarda todos los clientes que usan la carpeta; `installSkills` anota una entrada por cliente.
- `recordInstallation` usa como clave cliente y archivo.
- `pruneDeselected` recibe el plan: borra cada archivo que no se volvió a escribir (una vez) y olvida del registro las skills y hooks de los clientes que no están en el plan, aunque el archivo siga porque lo usa otro.
- Sin migración: un registro viejo con un solo cliente por archivo se corrige en la próxima aplicación.
- Test: Codex y Zed elegidos quedan los dos marcados; al desmarcar Codex la skill sigue y Codex queda desmarcado; al desmarcar los dos se borra.
