# Benchmarks de Unicorn

Para medir un agente (Codex, Claude Code, MiniMax Code u OpenCode) con y sin Unicorn, abrilo en la raíz del repo y pedile:

```
Leé bench/MEDIR.md y seguilo. Medí AGENTE con el modelo MODELO. Tenés autorización para el gasto.
```

[MEDIR.md](MEDIR.md) es el prompt. El agente corre las dos variantes solo, con Unicorn instalado y el login de siempre del cliente. Cada corrida deja su resumen en [resultados/](resultados/) (`<fecha UTC>_<agente>_<modelo>_<id>.md`): tablas y observaciones. Lo temporal queda en `C:\unicorn-bench` y se puede borrar. La [guía de la suite](general/README.md) explica los casos, cómo se verifica cada variante y el informe.

El kit anterior se borró del árbol. Se puede consultar en el historial de Git, bajo `bench/archive/`, en el commit `a5e8afe`.
