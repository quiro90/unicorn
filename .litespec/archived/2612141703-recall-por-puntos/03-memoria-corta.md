# 03 Memoria corta en `recall`

Estado: done · Requiere: 02

## Resultado

Si el mismo agente vuelve a consultar dentro de `[memory] recent_secs` (120 s por defecto), recibe puntos que todavía no vio.

## Decisiones

- **Qué se recuerda:** el id de cada punto mostrado completo. Los extractos no: si no, la IA no podría abrir el punto que le llamó la atención.
- **Dónde:** el mismo `tmp/recent.json`, con `Kind::Recalled`. La clave sigue siendo proyecto más agente.
- **Ids sin ruta:** `age` y `remember` resuelven rutas contra la raíz. `Recent` suma un par de métodos para claves que no son rutas, sin pasar por `relative`.
- **Alcance:** por punto, no por consulta. Vale también con otras palabras, por título o por fecha.
- **Orden de aplicación:** los ya vistos salen de los candidatos antes de elegir los principales, así entran los siguientes. En un tema pedido por título, repetir la consulta muestra los 25 anteriores.
- **Temas con todo visto:** no aparecen en secundarios. Si un tema conserva puntos sin ver, su extracto sale de uno de esos.
- **Conteos:** `… N more` cuenta los puntos del tema que no están en esta respuesta ni se vieron en la ventana.
- **Núcleo independiente de la CLI:** `recall` recibe el `Recent` ya cargado por parámetro, y así los tests fijan agente, archivo y hora.
- **Si falla el archivo:** no hay recuerdo y la consulta responde igual, como en las búsquedas.

## Avisos

- Con puntos omitidos: `-- N points already shown 40 s ago, omitted` al comienzo. La edad es la del más reciente. N cuenta los candidatos de esta consulta, no todo lo visto.
- Sin nada nuevo: `-- no other points than those shown 40 s ago; change the words or the period`. No se confunde con `no session memory for this`, que es que nada coincide.

## Tests

- Repetir la consulta trae otros puntos; otro agente, o pasada la ventana, recibe los primeros.
- Un punto visto como extracto sale completo al pedir su tema.
- Otra consulta que coincide con un punto ya visto no lo repite.
- Repetir un título con más de 25 puntos sigue con los anteriores.
- Todo visto: sale el aviso de que no hay otros.
- Las búsquedas de archivos no ven los ids de `recall`, ni al revés.
