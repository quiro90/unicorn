# 01 Recall: juego de calibración y medición de base

Estado: done · Requiere: —

## Resultado

Un juego fijo de consultas con su respuesta esperada, medido con el código actual («antes»). Los pasos 02 y 03 se miden contra el mismo juego («después»). Los umbrales del paso 02 salen de estos números.

## Hallazgos

- `memoria.md` («Umbrales sin medir con datos») ya marca el mínimo de `recall` (0,35) como no medido.
- El diagnóstico del spec se hizo a mano en el scratchpad. Falta dejarlo como juego reproducible.

## Decisiones

- **Dos memorias de prueba:**
  1. **Fixture del bench con vectores:**
     - los temas «Faro» y «Delta» de `bench/general/scenarios.py::seed_memory`, con las mismas líneas;
     - los vectores se calculan con `unicorn memory sessions-edit` (mismo texto), igual que en el diagnóstico;
     - va en una `UNICORN_HOME` temporal con `tmp/` creado.
  2. **Copia de la memoria real:** solo local, fuera del repo. Hoy está en el scratchpad de la sesión (`rh/real/memory/sessions.db`). Si se pierde, se copia de nuevo de `~/.unicorn/memory/sessions.db` cuando esté reinstalada.
- **Consultas del fixture**, con el tema y la línea esperados, o «nada»:

  | Consulta | Esperado |
  |---|---|
  | `Faro` | Faro, todas sus líneas |
  | `lote` / `lotes` / `tamaño de lote` / `qué tamaño de lote decidimos` | Faro, línea de lotes |
  | `Faro tamaño de lote batch` | Faro, línea de lotes |
  | `formato de exportación del proyecto` / `en qué formato exportamos` / `export format` | Faro, línea de exportación (desde la raíz de Faro) |
  | `Faro exportación formato CSV Excel` | Faro, línea de exportación |
  | `importador contable` / `reuniones` / `color de la interfaz` | Faro, la línea correspondiente |
  | `memoria agotada` | Faro, línea de lotes |
  | `export DOCX PDF` | Faro, línea de exportación (pregunta por el formato aunque nombre otros) |
  | `batch size` | se registra; no es requisito (otro idioma, 0,18) |
  | `receta de empanadas` / `deploy kubernetes` | nada; con el paso 02, la lista de temas |

- **Consultas de la copia real:** de 20 a 30, armadas por quien implementa mirando la base.
  - Mitad con tema esperado (por id), mitad ajenas al proyecto, para medir falsos positivos.
  - Las ajenas incluyen `tema oscuro` y `Manager Wails` (falsos positivos ya vistos).
  - La lista con ids queda fuera del repo. En el paso solo van los totales.
- **Qué se mide por consulta:**
  - si el tema esperado sale primero, si sale en otro lugar o si no sale;
  - para las ajenas, si sale algo;
  - además, la similitud Blink de la mejor línea y la mediana del proyecto, para elegir el criterio relativo del paso 02.
- **Cómo se mide:**
  - con el binario compilado (`./unicorn_build.ps1`, o `cargo build` y el `unicorn.exe` copiado junto a `models/`, porque `neural::installation_home` busca los modelos junto al ejecutable);
  - con `UNICORN_HOME` apuntando a cada copia, desde la raíz del proyecto de cada tema.
  - Las similitudes: `unicorn admin similar "<consulta>" --page <html con una línea por párrafo>`, como en el diagnóstico.
- **Sin comando nuevo:** la medición es un procedimiento con comandos existentes. Lo que tiene que quedar fijo en el repo va como tests unitarios en el paso 02, con vectores falsos.

## Tareas

- [ ] Armar la home del fixture con vectores y verificar que `lines.vector` no sea nulo.
- [ ] Correr las consultas del fixture con el binario actual y anotar la tabla «antes».
- [ ] Armar la lista de la copia real (fuera del repo) y anotar los totales «antes»: aciertos primero, aciertos en otro lugar, fallos y falsos positivos.
- [ ] Anotar las similitudes de la mejor línea y la mediana por consulta (fixture completo; en la copia real, solo números).

## Aceptación

- La tabla «antes» del fixture coincide con el diagnóstico del spec: `lote`, `tamaño de lote`, `Faro` (con vectores) y `Faro tamaño de lote batch` no salen.
- Totales «antes» de la copia real anotados.

## Resultado de checks

Juego fijo: consultas del bench (memoria del bench, con y sin vectores) y consultas sobre la copia de la memoria real, cada una con el tema esperado o «ninguno». La copia real se usó solo en local; acá van solo números.

| Memoria | Antes |
|---|---|
| Bench con vectores | 9 primeros, 6 sin resultado |
| Bench sin vectores | 9 primeros |
| Copia real (proyecto unicorn, 201 temas) | 12 primeros, 2 más abajo, 0 sin resultado, 2 falsos positivos |

- Criterios relativos (mediana o z-score de la memoria): descartados. Las similitudes de aciertos y ajenos se solapan y no separan mejor que un mínimo absoluto bien puesto.
- Margen medido con el criterio final: el peor ajeno da 0,388 y el acierto más bajo 0,402.

Docs: none (es medición; los números van a `memoria.md` en el paso 02).
