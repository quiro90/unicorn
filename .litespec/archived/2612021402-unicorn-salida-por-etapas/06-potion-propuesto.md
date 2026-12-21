# 06 Potion propuesto por el instalador

**Estado:** done (2026-12-02). Prerrequisito: 03. Paso chico agregado por el usuario.

**Resultado:** el instalador propone potion como motor semántico; la persona puede elegir Qwen o ninguno.

## Acuerdo

Decisión del usuario sobre el bloqueo del paso 03 (2026-12-02): "a potion lo dejaría por propuesta (desde el instalador) activo por defecto... debe sumar seguramente... no creo que reste". Se deja la activación como está: corre solo con 2+ palabras conceptuales. Con la caché suma ~0,1–0,2 s y la primera consulta suma +1,3 s. Además pasa a ser la opción propuesta del instalador. La aceptación del paso 03 ("si no suma, apagar por defecto") queda reemplazada por esta decisión.

## Tareas

- [x] `installer/wizard.go`: el menú "Motor semántico" preselecciona potion ("potion: rápido (recomendado)"), y `--yes` sin `--engine` instala potion (antes, ninguno).
- [x] `installer/options_test.go::TestYesUsesDefaults`: espera `enginePotion`.
- [x] Docs: `instalador.md`, `semantica.md`, `README.md` y `README.ES.md`.

## Aceptación

- `go vet` y `go test` del instalador en verde.
- Con `--engine none` o eligiendo "Ninguno", todo sigue igual que antes (solo léxico).

## Hecho

- Cambios en `wizard.go` y `options_test.go`. Además se arreglaron dos tests del instalador que habían quedado con el texto viejo de la skill del paso 05: `TestRepoSkill`, cuyo tope sube de 30 a 40 líneas porque el paso 05 aceptó ≈ 40, y `TestAgentsBlockIsTheSkillText`, que ahora espera el nuevo comienzo "Put `unicorn` in front of the usual tools".

Checks: `go vet ./...` y `go test ./...` en `installer/`: ok.

Docs: instalador.md y semantica.md: potion es la opción propuesta; `--yes` instala potion.
