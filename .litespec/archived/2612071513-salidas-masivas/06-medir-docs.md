# 06 · Medición corta y documentación

Requiere: 03, 04, 05

## Resultado

- Medición con pocas salidas reales: `Get-ChildItem -Recurse` del repo, `Select-String` amplio, un comando repetido y una página web grande. Antes y después, en tokens y tiempo. Sirve para confirmar que ×9 y ×2,5 dan un resultado razonable o para proponer otros valores por defecto.
- Documentación viva al día:
  - [hook.md](../../docs/hook.md): salida completa, techo masivo y repetición;
  - [cli.md](../../docs/cli.md): las dos opciones de `[output]`;
  - [fuentes.md](../../docs/fuentes.md) y [reduccion.md](../../docs/reduccion.md): techo en el contenido web;
  - [estado.md](../../docs/estado.md): la tabla de corto plazo y el marcador que apunta al archivo del agente.

## Aceptación

- Verificación global de `AGENTS.md`; la medición queda en el spec.
- Pendiente para el usuario: probar en Claude Code con una salida de más de 30.000 caracteres.

Docs: las de arriba.
