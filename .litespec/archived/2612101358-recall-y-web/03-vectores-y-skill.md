# 03 Vectores sin carpeta y skill de recall

Estado: done · Requiere: 02 (la línea de la skill describe el recall nuevo)

## Resultado

1. Calcular vectores ya no falla en silencio cuando falta la carpeta temporal de la home.
2. La skill orienta a consultas cortas en `recall` y aclara que lo recordado son notas, no archivos que haya que buscar.

## Hallazgos

- `neural::embed` (`neural.rs:356-368`) abre `VectorCache::open(&temp_state_dir().join(CACHE_FILE))`. `semantic.rs::VectorCache::open` (126-132) hace `Connection::open` sin crear la carpeta. Si falta `<home>/tmp`, devuelve error, `embed` devuelve `None` y quien llama sigue sin vector:
  - `sessions-edit` guarda líneas sin vector;
  - la corrida de sesiones guarda notas sin vector;
  - `recall` busca sin Blink.
  - Reproducido el 2026-12-10 con una home sin `tmp/`.
- `skills/unicorn/SKILL.md`: `Past sessions: unicorn recall "topic" [--since 3d|YYYY-MM-DD] [--until 1d] (UTC; a hint: verify)`.
  - En el bench, los modelos escribieron listas de 4 a 5 palabras con hipótesis.
  - Ante «verify» siguieron buscando, en el disco y con más `recall`, una confirmación que no existe.

## Decisiones

- `VectorCache::open` crea la carpeta padre (`create_dir_all`) antes de abrir. Es el único lugar que la necesita.
- **Línea de la skill** (propuesta; el texto final se ajusta al tope de tokens):
  `Past sessions: unicorn recall "topic title or 1-3 words" [--since 3d|YYYY-MM-DD] [--until 1d] (UTC; notes, not files; newer code wins)`
  - «notes, not files»: no hay nada que buscar en el disco.
  - «newer code wins»: si el código cambió después de la nota, vale el código. Conserva el sentido de «hint: verify» sin pedir una verificación que no existe.
- El hook usa la misma skill como guía de inicio: no hay otro texto que tocar.

## Tareas

- [ ] `semantic.rs::VectorCache::open`: crear la carpeta padre.
- [ ] Test: abrir la caché en una ruta con carpeta inexistente funciona.
- [ ] `SKILL.md`: la línea nueva, con LF. El test de < 450 tokens tiene que pasar.
- [x] Docs: `semantica.md`, si nombra la caché (la carpeta se crea sola); `memoria.md`, la frase «Es una pista: el agente verifica en el código» alineada con la skill.

## Aceptación

- `cargo test --workspace` en verde, incluido el test de tokens de la skill.
- Reproducción: con una home sin `tmp/`, `unicorn memory sessions-edit --note N --lines …` deja `lines.vector` con valor.

## Resultado de checks

- `VectorCache::open` crea la carpeta padre. Test: `the_cache_creates_its_missing_folder`.
- Skill: `Past sessions: unicorn recall "title or 1-3 words" [--since 3d] [--until 1d] (UTC; code wins)`. El tope de 450 tokens pasa (`run::tests`, 40 ok).

Docs: memoria, semantica. La caché de vectores crea su carpeta; la skill pide consultas cortas a `recall`.
