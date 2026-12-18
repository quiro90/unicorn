// Los textos de Avanzado en español e inglés. Las claves, su orden y sus rangos vienen de Rust
// (`unicorn settings`); una clave sin texto se muestra con su nombre. Se traducen al mostrarlos: acá
// van los dos idiomas.
import type { IconName } from '../icons'

// título y descripción breve de cada clave: qué hace y en qué afecta
export const texts: Record<string, [string, string, string, string]> = {
  'output.max_candidates': ['Resultados con contenido', 'Results with content', 'Cuántos resultados se muestran con su código o texto. Más da contexto; menos, respuestas más cortas.', 'How many results are shown with their code or text. More gives context; fewer, shorter answers.'],
  'output.min_tokens': ['Piso sin recorte porcentual', 'Floor without percentage cut', 'Hasta esta cantidad de tokens Unicorn solo reordena sin aplicar recorte porcentual. Por encima, ningún techo porcentual baja de este piso.', 'Up to this many tokens Unicorn only reorders without percentage cutting. Above it, no percentage ceiling drops below this floor.'],
  'output.max_tokens': ['Techo de seguridad', 'Safety ceiling', 'Techo indicativo para toda salida (búsquedas, listados, documentos, web y volcados sin filtro). Frena en límite de línea o bloque sin rellenar.', 'Indicative ceiling for every output (searches, listings, documents, web and unfiltered dumps). Stops cleanly on line or block boundaries without padding.'],
  'output.search_high_percent': ['Porcentaje de alta relevancia', 'High-relevance share', 'Porcentaje máximo del tamaño original asignado a los resultados de alta relevancia con extracto.', 'Maximum percentage of the original size allocated to high-relevance results with excerpts.'],
  'output.search_rest_percent': ['Porcentaje de baja relevancia', 'Low-relevance share', 'Porcentaje máximo del tamaño original asignado al listado de baja relevancia. 0 lo omite.', 'Maximum percentage of the original size allocated to the low-relevance listing. 0 omits it.'],
  'output.list_percent': ['Porcentaje de listados filtrados', 'Filtered listing share', 'Porcentaje máximo del tamaño original asignado a listados filtrados con --words o --weight y a post-tool.', 'Maximum percentage of the original size allocated to listings filtered with --words or --weight and to post-tool.'],
  'output.related_tokens': ['Espacio para «related»', 'Room for “related”', 'Tokens del anexo con definiciones que usa el código mostrado. 0 lo apaga.', 'Tokens for the annex with definitions used by the shown code. 0 turns it off.'],
  'output.related_max': ['Definiciones relacionadas', 'Related definitions', 'Cuántas definiciones puede sumar el anexo «related». 0 lo apaga.', 'How many definitions the “related” annex can add. 0 turns it off.'],
  'output.often_used_max': ['Archivos sugeridos', 'Suggested files', 'Cuántos archivos relacionados se sugieren después de una búsqueda («often used with»). 0 lo apaga.', 'How many related files are suggested after a search (“often used with”). 0 turns it off.'],
  'memory.relations_mb': ['Tope de espacio', 'Space limit', 'Cuánto puede ocupar en disco. Al llenarse se olvidan primero las relaciones menos usadas.', 'How much disk it may take. When full, the least used relations go first.'],
  'memory.recent_secs': ['Memoria corta', 'Short-term memory', 'Cuánto recuerda Unicorn lo que ya le entregó a cada agente. Si el agente vuelve a buscar dentro de este tiempo, ve primero lo que no vio. unicorn recall no le repite puntos.', 'How long Unicorn remembers what it already gave each agent. If the agent searches again within this time, it sees what it missed first. unicorn recall does not repeat points.'],
  'search.test_weight': ['Peso de los tests', 'Weight of tests', 'Cuánto pesan los archivos de tests de tu proyecto (por ejemplo foo_test.rs) frente al resto del código. 1 = igual; menos, aparecen más abajo.', 'How much your project’s test files (for example foo_test.rs) weigh against the rest of the code. 1 = the same; lower, they rank further down.'],
  'search.noise_weight': ['Peso de archivos generados', 'Weight of generated files', 'Archivos que no se escriben a mano: generados, de terceros (vendor) y lockfiles. 1 = igual que el resto.', 'Files not written by hand: generated, third-party (vendor) and lock files. 1 = same as the rest.'],
  'search.docs_weight': ['Peso de la documentación', 'Weight of docs', 'Cuánto pesan README y .md cuando buscás código. 1 = igual que el código.', 'How much README and .md files weigh when you search code. 1 = same as code.'],
  'search.omit_unrelated_from': ['Ocultar lo que no tiene relación', 'Hide what is unrelated', 'Si al menos esta cantidad de archivos no contiene ninguna de las palabras buscadas, se ocultan. Más alto, se oculta menos.', 'If at least this many files contain none of the searched words, they are hidden. Higher, less is hidden.'],
  'search.max_files': ['Archivos que se ordenan', 'Files that get ranked', 'Cuántos archivos se ordenan por relevancia; el resto queda en el orden de la herramienta. Más es más preciso y más lento.', 'How many files are ranked by relevance; the rest keep the tool order. More is more precise and slower.'],
  'search.exclude': ['Exclusiones', 'Exclusions', 'Lo que no aparece cuando el agente busca o lista, una ruta por línea, desde la raíz del proyecto y con la sintaxis de .gitignore (dist/, *.min.js). Si el agente pide ese archivo o carpeta por su nombre, se muestra.', 'What does not appear when the agent searches or lists, one path per line, from the project root and with .gitignore syntax (dist/, *.min.js). If the agent asks for that file or folder by name, it is shown.'],
  'recall.points': ['Puntos principales', 'Main points', 'Cuántos puntos completos devuelve unicorn recall como máximo: los más relevantes de todos los temas, agrupados por tema. Si responden menos, devuelve menos.', 'How many whole points unicorn recall returns at most: the most relevant across all topics, grouped by topic. If fewer answer, it returns fewer.'],
  'recall.extracts': ['Temas secundarios', 'Secondary topics', 'Cuántos temas más menciona unicorn recall, con un extracto breve de lo que coincide. 0 = ninguno.', 'How many more topics unicorn recall mentions, with a short extract of what matches. 0 = none.'],
  'sessions_cloud.response_secs': ['Espera por proveedor', 'Wait per provider', 'Segundos que puede tardar un proveedor en empezar a responder. Si se pasa, sigue el próximo.', 'Seconds a provider may take to start answering. Past that, the next one is used.'],
  'sessions_cloud.penalty_minutes': ['Pausa tras un fallo', 'Pause after a failure', 'Minutos sin usar un proveedor después de un fallo ocasional o una demora.', 'Minutes without using a provider after an occasional failure or a delay.'],
  'sessions_cloud.quota_hours': ['Pausa sin cupo', 'Out-of-quota pause', 'Horas sin usar un proveedor que se quedó sin cupo o rechazó la clave. Si dice cuándo se renueva, vale eso.', 'Hours without using a provider that ran out of quota or rejected the key. If it says when it renews, that wins.'],
  'run.max_lines': ['Líneas que se analizan', 'Lines that are analyzed', 'Cuántas líneas de la salida de rg, find o ls analiza Unicorn antes de ordenar. No es lo que recibe el agente: eso lo deciden los topes de Salida. Si se pasa, avisa para acotar la búsqueda.', 'How many lines of the rg, find or ls output Unicorn analyzes before ranking. It is not what the agent gets: the Output limits decide that. Past it, it asks to narrow the search.'],
  'run.timeout_secs': ['Tiempo de la herramienta', 'Tool time limit', 'Segundos que puede tardar rg, find o ls antes de cortarse; se usa lo leído hasta ahí.', 'Seconds rg, find or ls may take before being cut; what was read so far is used.'],
  'strikes.empty': ['Búsquedas vacías antes de parar', 'Empty searches before stopping', 'Búsquedas parecidas sin resultados antes de pedirle al agente que cambie de enfoque.', 'Similar searches without results before asking the agent to change approach.'],
  'strikes.weak': ['Búsquedas flojas antes de parar', 'Weak searches before stopping', 'Búsquedas parecidas con resultados flojos antes de pedirle al agente que cambie de enfoque.', 'Similar searches with weak results before asking the agent to change approach.'],
  'semantic.candidates': ['Candidatos por significado', 'Candidates by meaning', 'Cuántos candidatos reordena Blink por significado en cada ventana. Más es más preciso y más lento.', 'How many candidates Blink reorders by meaning per window. More is more precise and slower.'],
  'semantic.timeout_secs': ['Tiempo de la etapa semántica', 'Semantic step time limit', 'Segundos antes de seguir solo con el orden léxico.', 'Seconds before continuing with lexical order only.'],
  'semantic.idle_minutes': ['Modelos en memoria', 'Models kept in memory', 'Minutos que los modelos quedan cargados después de la última búsqueda (~330 MB). 0 los carga en cada búsqueda.', 'Minutes the models stay loaded after the last search (~330 MB). 0 loads them on every search.'],
  'web.top': ['Resultados con extracto', 'Results with excerpt', 'Resultados web que se muestran con un extracto de la página.', 'Web results shown with an excerpt of the page.'],
  'web.suggestions': ['Resultados en una línea', 'One-line results', 'Resultados web extra que se muestran solo con título y enlace.', 'Extra web results shown with title and link only.'],
  'web.footer_tokens': ['Pie de la respuesta web', 'Web answer footer', 'Tokens para lo omitido y los enlaces relacionados. 0 lo apaga.', 'Tokens for what was omitted and related links. 0 turns it off.'],
  'web.log_limit': ['Registros de búsquedas', 'Search logs', 'Últimos registros por proveedor que se guardan en Búsquedas Web (sin respuestas ni claves). 0 lo apaga y borra los guardados.', 'Latest per-provider records kept in Web search (no answers or keys). 0 turns it off and clears saved records.'],
  'web.answer_tokens': ['Respuesta de una API', 'API answer', 'Techo indicativo en tokens de la respuesta de una API inteligente, cuando hay clave.', 'Indicative token ceiling of a smart API answer, when there is a key.'],
  'web.answer_top': ['Fuentes con extracto', 'Sources with excerpt', 'Con respuesta de API: resultados que también se muestran con extracto.', 'With an API answer: results also shown with an excerpt.'],
  'web.answer_suggestions': ['Fuentes en una línea', 'One-line sources', 'Con respuesta de API: resultados extra solo con título y enlace.', 'With an API answer: extra results with title and link only.'],
  'web.answer_content_tokens': ['Extractos junto a la API', 'Excerpts next to the API', 'Con respuesta de API: tokens de los extractos de las fuentes.', 'With an API answer: tokens of the source excerpts.'],
  'web.candidates': ['Candidatos por fuente', 'Candidates per source', 'Cuántos resultados se piden a cada fuente web antes de ordenarlos.', 'How many results are requested from each web source before ranking.'],
  'web.api_penalty_minutes': ['Pausa tras fallo de API', 'API failure pause', 'Minutos antes de volver a consultar el proveedor después de un fallo ocasional o una demora.', 'Minutes before trying the provider again after an occasional failure or a delay.'],
  'web.api_quota_hours': ['Pausa sin cupo', 'Out-of-quota pause', 'Horas en pausa si la API se quedó sin cupo o rechazó la clave. Si el proveedor dice cuándo se renueva, vale eso. Guardar otra clave la levanta.', 'Hours paused when the API is out of quota or rejected the key. If the provider says when it renews, that wins. Saving another key lifts it.'],
  'web.timeout_secs': ['Tiempo por fuente', 'Time per source', 'Segundos que se espera a cada fuente web.', 'Seconds to wait for each web source.'],
  'web.page_bytes': ['Tamaño de una página', 'Page size', 'Cuánto se descarga de una página como mucho.', 'How much of a page is downloaded at most.'],
}

export const groups: Record<string, [string, string, IconName]> = {
  output: ['Salida', 'Output', 'terminal'],
  noise: ['Prioridad por tipo de archivo', 'Priority by file type', 'search'],
  exclude: ['Exclusiones', 'Exclusions', 'folder'],
  extras: ['Anexos', 'Annexes', 'link'],
  semantic: ['Motor semántico', 'Semantic engine', 'spark'],
  run: ['Ejecución', 'Execution', 'clock'],
  strikes: ['Búsquedas sin resultado', 'Searches without results', 'refresh'],
  web: ['Búsqueda web', 'Web search', 'globe'],
  answers: ['Con API inteligente', 'With a smart API', 'key'],
  sources: ['Fuentes', 'Sources', 'database'],
}

export const units: Record<string, [string, string]> = {
  tokens: ['tokens', 'tokens'], results: ['resultados', 'results'], files: ['archivos', 'files'], lines: ['líneas', 'lines'],
  secs: ['s', 's'], minutes: ['min', 'min'], hours: ['h', 'h'], bytes: ['KB', 'KB'], mb: ['MB', 'MB'], searches: ['búsquedas', 'searches'], entries: ['registros', 'entries'], weight: ['', ''], percent: ['%', '%'],
}
