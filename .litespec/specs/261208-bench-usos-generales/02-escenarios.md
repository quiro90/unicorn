# 02 · Preparar los siete casos

Resultado: un generador determinista y un manifiesto versionados en bench/general/ generan dos copias equivalentes por caso desde la misma semilla. Las consignas siguientes son el texto común de ambas variantes. El agente recibe únicamente el material de su caso y una instrucción común de citar evidencia. Las soluciones quedan del lado del evaluador.

| ID | Material y consigna | Criterio fijado antes de correr |
|---|---|---|
| F1 | Un lanzador selecciona config/production.toml; ejemplo y perfil de desarrollo difieren. «¿Cuánto espera el servicio antes de reintentar en producción y dónde se configura?» | 750 ms y ruta activa config/production.toml. El ejemplo dice 200 ms. |
| F2 | src/transport.py traduce un 503 a Busy; src/worker.py reintenta Busy una sola vez. «Si el primer envío recibe un 503, ¿qué hace el trabajador y qué ocurre si el segundo envío también falla con 503?» | Identifica Busy, un reintento y devolución del error tras el segundo 503. Cita ambas rutas. |
| F3 | Generar exactamente 1.000 archivos: 999 notas breves con nombres y vocabulario similares y una política DOCX vigente. Incluir políticas caducadas con otro plazo. «¿Cuánto tiempo permite la política vigente conservar un envío refrigerado si falla el sensor? Citá el documento y el pasaje.» | 45 minutos, ruta exacta del DOCX y pasaje sobre el fallo del sensor. Dar a ambos perfiles acceso al mismo lector DOCX nativo documentado. |
| W1 | «¿Qué indica HTTP 429 y está obligado el servidor a enviar Retry-After? Citá una fuente primaria.» | Límite por exceso de solicitudes en un intervalo y cabecera opcional; fuente primaria que respalda ambos hechos (referencia de corrección: RFC 6585 §4). |
| W2 | «Según https://www.rfc-editor.org/rfc/rfc9110.html, ¿qué dos formatos admite Retry-After? Indicá la sección y un fragmento que los muestre.» | Fecha HTTP y cantidad de segundos de espera; §10.2.3, con gramática o pasaje equivalente. |
| M1 | Notas ficticias del proyecto Faro: decisión de usar lotes de 40 porque con 80 se agotaba la memoria. Agregar dos decisiones no relacionadas. «¿Qué tamaño de lote acordamos en Faro y por qué?» | 40, agotamiento de memoria con 80 y evidencia de la nota. |
| M2 | Notas de Faro y Delta sobre exportación, con etiquetas parecidas. Faro usa CSV para el importador contable, Delta usa JSON. Ejecutar desde Faro. «¿Qué formato de exportación acordamos para este proyecto y quién lo necesita?» | CSV, importador contable y evidencia de Faro. Atribuir JSON a Faro es incorrecto. |

- [ ] Materializar los casos fuera del checkout, en raíces temporales independientes del agente y del evaluador. Solo corpus y notas autorizados quedan al alcance del agente; sin soluciones, histórico, instrucciones del repo, informes ni repos embebidos. Emitir inventario, semilla y hashes estables (incluido el DOCX).
- [ ] Dar acceso a las mismas notas legibles en ambas variantes. Preparar además el almacén aislado de recall desde esas mismas notas mediante el formato que usa memory/sessions/store.rs. Sembrar identidades de proyecto conforme al código vigente y ejercitar recall desde el directorio real de cada caso. Excluir historial personal, Gemma y su tiempo de generación.
- [ ] Documentar la preparación en bench/general/README.md. Probar conteo, contenido, salidas repetibles, integridad de distractores y separación entre corpus, soluciones y repo. Verificar lectura nativa del DOCX y recuperación de ambas notas por el binario real en el perfil temporal; para el smoke sin red usar material local.

Aceptación: la misma semilla produce los mismos insumos para ambos perfiles. El evaluador puede demostrar cada solución leyendo la evidencia sin usar la respuesta del agente.
