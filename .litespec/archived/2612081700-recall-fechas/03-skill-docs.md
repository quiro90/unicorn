# 03 — Skill y docs

- `skills/unicorn/SKILL.md`: la línea de sesiones pasa a

  ```
  Past sessions: unicorn recall "topic" [--since 3d|YYYY-MM-DD] [--until ...] (UTC; a hint: verify)
  ```

  Sigue siendo una sola línea, con LF y menos de 450 tokens; el test existente lo controla. El hook entrega la misma guía, así que no cambia nada más.
- `.litespec/docs/memoria.md`, sección «En caliente»:
  - la firma con `--since` y `--until`;
  - qué se filtra (líneas, por la fecha de su nota, en UTC);
  - el modo sin consulta;
  - el mensaje cuando no hay notas en la ventana.
- `.litespec/docs/cli.md`: los flags de `recall`, si la nota lista su superficie.
