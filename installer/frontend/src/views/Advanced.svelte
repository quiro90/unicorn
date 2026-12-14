<script lang="ts">
  // Opciones avanzadas: cuánto devuelve Unicorn, cuánto ruido entra y cómo trabajan las memorias.
  // Las claves, pestañas, grupos, rangos y valores por defecto vienen de Rust (`unicorn settings`);
  // acá solo están los textos de cada una. Los cambios quedan en borrador hasta Guardar, y Rust
  // los valida antes de escribir. El intervalo y el tope de la memoria de sesiones no están en el
  // catálogo (el intervalo reprograma la tarea): entran al mismo borrador y los guarda Go.
  import { SvelteMap } from 'svelte/reactivity'
  import { app } from '../lib/app.svelte'
  import { errorText } from '../lib/errors'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { Setting } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { IconName } from '../lib/icons'
  import Heading from './Heading.svelte'
  import Icon from '../components/Icon.svelte'
  import ConfirmDialog, { type Confirmation } from '../components/ConfirmDialog.svelte'
  import Tabs from '../components/Tabs.svelte'
  import { attempt } from '../lib/actions'
  import { SESSION_INTERVALS } from '../lib/sessions'
  import Toggle from '../components/Toggle.svelte'
  import LlamaArgs from './LlamaArgs.svelte'

  type Value = number | string[]
  const TABS = ['search', 'web', 'memory'] as const
  type Tab = (typeof TABS)[number]
  // el rango que acepta SessionsSetBudget (sessions.go)
  const SESSION_BUDGET = { min: 300, max: 3072 }

  let items = $state<Setting[] | null>(null)
  let loadError = $state('')
  let tab = $state<Tab>(app.takeTab(TABS, 'search'))
  let saving = $state(false)
  let confirm = $state<Confirmation | null>(null)
  // lo de la memoria de sesiones que no está en el catálogo, y cómo lo guarda Go cada uno (el
  // intervalo reprograma la tarea; el tope y la opción escriben [sessions])
  type SessionsValues = { interval: number; budget: number; whileAway: boolean }
  type SessionsField = keyof SessionsValues
  const SESSIONS_SAVE: { [K in SessionsField]: (v: SessionsValues[K]) => Promise<unknown> } = {
    interval: (v) => ManagerService.SessionsSetInterval(v),
    budget: (v) => ManagerService.SessionsSetBudget(v),
    whileAway: (v) => ManagerService.SessionsSetWhileAway(v),
  }
  const SESSIONS_FIELDS = Object.keys(SESSIONS_SAVE) as SessionsField[]
  // lo de la memoria de sesiones se ve siempre, pero solo se edita con ella activa
  let sessions = $state<({ enabled: boolean } & SessionsValues) | null>(null)
  const sessionsOn = $derived(!!sessions?.enabled)
  // lo editado sin guardar, por clave
  const draft = new SvelteMap<string, Value>()
  // lo de la memoria de sesiones sin guardar
  let sessionsDraft = $state<Partial<SessionsValues>>({})

  // título y descripción breve de cada clave: qué hace y en qué afecta
  const texts: Record<string, [string, string, string, string]> = {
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

  const groups: Record<string, [string, string, IconName]> = {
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

  const units: Record<string, [string, string]> = {
    tokens: ['tokens', 'tokens'], results: ['resultados', 'results'], files: ['archivos', 'files'], lines: ['líneas', 'lines'],
    secs: ['s', 's'], minutes: ['min', 'min'], hours: ['h', 'h'], bytes: ['KB', 'KB'], mb: ['MB', 'MB'], searches: ['búsquedas', 'searches'], weight: ['', ''], percent: ['%', '%'],
  }

  // los bytes se muestran en KB: 1048576 es más difícil de leer que 1024
  const shown = (s: Setting, v: number) => (s.unit === 'bytes' ? v / 1024 : v)
  const stored = (s: Setting, v: number) => (s.unit === 'bytes' ? Math.round(v * 1024) : v)
  const step = (s: Setting) => shown(s, s.step)
  // los pesos tienen un rango corto con decimales: se leen mejor con deslizador que tecleados
  const slider = (s: Setting) => s.unit === 'weight'
  const sliderText = (_s: Setting, v: number) => v.toFixed(2)

  const visible = $derived((items ?? []).filter((s) => s.tab === tab))
  const grouped = $derived.by(() => {
    const out: [string, Setting[]][] = []
    for (const s of visible) {
      const last = out[out.length - 1]
      if (last && last[0] === s.group) last[1].push(s)
      else out.push([s.group, [s]])
    }
    return out
  })
  const pending = $derived([...draft.entries()].filter(([k, v]) => !same(v, item(k)?.value as Value)))
  // los campos de sesiones con un borrador distinto de lo guardado
  const sessionsChanged = $derived(SESSIONS_FIELDS.filter((k) => sessionsDraft[k] !== undefined && sessionsDraft[k] !== sessions?.[k]))
  const changes = $derived(pending.length + sessionsChanged.length)
  const memoryGroup = (group: string) => (items ?? []).filter((s) => s.tab === 'memory' && s.group === group)

  load()
  loadSessions()

  async function loadSessions() {
    try {
      const s = await ManagerService.SessionsStatus()
      sessions = { enabled: !!s.enabled, interval: s.interval, budget: s.budget_mb, whileAway: s.while_away }
    } catch {
      sessions = null
    }
  }

  async function load() {
    try {
      items = await ManagerService.AdvancedSettings()
      loadError = ''
      draft.clear()
    } catch (err) {
      loadError = errorText(err)
    }
  }

  function item(key: string) {
    return items?.find((s) => s.key === key)
  }

  function value(s: Setting): Value {
    return draft.get(s.key) ?? (s.value as Value)
  }

  function same(a: Value | undefined, b: Value | undefined) {
    return JSON.stringify(a) === JSON.stringify(b)
  }

  function outside(s: Setting): boolean {
    const v = value(s)
    if (Array.isArray(v)) return v.length > s.max
    return Number.isNaN(v) || v < s.min || v > s.max || (s.kind === 'int' && !Number.isInteger(v))
  }

  function setNumber(s: Setting, text: string) {
    draft.set(s.key, stored(s, Number(text)))
  }

  function setGlobs(s: Setting, text: string) {
    draft.set(s.key, text.split('\n').map((l) => l.trim()).filter(Boolean))
  }

  function number(v: unknown, s: Setting) {
    return Array.isArray(v) ? v.join(', ') || '—' : `${shown(s, Number(v))} ${app.t(...units[s.unit] ?? ['', ''])}`.trim()
  }

  function tip(s: Setting) {
    const range = s.kind === 'globs' ? `${app.t('hasta', 'up to')} ${s.max}` : `${shown(s, s.min)}–${shown(s, s.max)}`
    return `${s.key} · ${app.t('rango', 'range')} ${range} · ${app.t('por defecto', 'default')} ${number(s.default, s)}`
  }

  // save devuelve si quedó todo guardado: el aviso de cambios sin guardar sigue solo en ese caso.
  // Cada parte se guarda por su lado; si una falla, lo demás queda guardado y se avisa cuál.
  async function save(): Promise<boolean> {
    if (changes === 0) return true
    if (saving) return false
    saving = true
    const failed: string[] = []
    const attempt = async (what: () => Promise<unknown>, done: () => unknown) => {
      try {
        await what()
        await done()
      } catch (err) {
        failed.push(errorText(err))
      }
    }
    if (pending.length) await attempt(() => ManagerService.SetAdvanced(Object.fromEntries(pending)), () => load())
    for (const key of [...sessionsChanged]) {
      await attempt(() => saveSessions(key), () => (sessionsDraft[key] = undefined))
    }
    await loadSessions()
    saving = false
    if (failed.length) app.say(failed.join(' · '), true)
    else app.say(app.t('Guardado', 'Saved'))
    return failed.length === 0
  }

  function saveSessions<K extends SessionsField>(key: K) {
    return SESSIONS_SAVE[key](sessionsDraft[key] as SessionsValues[K])
  }

  // lo que muestra un campo de sesiones: el borrador o, si no hay, lo guardado
  function sessionsValue<K extends SessionsField>(key: K): SessionsValues[K] | undefined {
    return sessionsDraft[key] ?? sessions?.[key]
  }

  function discard() {
    draft.clear()
    sessionsDraft = {}
  }

  // el borrador vive en esta página: al salir o cerrar con algo pendiente, la app pregunta
  $effect(() => {
    app.guard = { dirty: () => changes > 0, save, discard }
    return () => (app.guard = null)
  })

  // vuelve una clave a su valor por defecto: descarta el borrador y, si estaba guardada, la saca
  // del archivo
  function resetOne(s: Setting) {
    draft.delete(s.key)
    if (!same(s.value as Value, s.default as Value)) reset([s.key])
  }

  async function reset(keys: string[]) {
    if (await attempt(() => ManagerService.ResetAdvanced(keys), app.t('Valores por defecto restablecidos', 'Defaults restored'))) await load()
  }

  function askResetAll() {
    confirm = {
      title: app.t('¿Restablecer todo?', 'Restore everything?'),
      text: app.t('Todas las opciones avanzadas vuelven a su valor por defecto. El resto de unicorn.toml no se toca, y tampoco el intervalo, el tope, «seguir procesando» ni llama-server de la memoria de sesiones.', 'Every advanced option goes back to its default. The rest of unicorn.toml is kept, and so are the interval, the limit, «keep processing» and llama-server of session memory.'),
      label: app.t('Restablecer todo', 'Restore all'),
      action: () => reset([]),
    }
  }
</script>

<Heading eyebrow={app.t('Ajustes finos', 'Fine tuning')} title={app.t('Avanzado', 'Advanced')}
  text={app.t('Cuánto devuelve Unicorn, cuánto ruido entra en cada búsqueda y cómo trabajan las memorias. Pasá el mouse sobre un nombre para ver la clave, el rango y el valor por defecto.', 'How much Unicorn returns, how much noise gets into each search and how the memories work. Hover a name to see the key, the range and the default.')}>
  {#snippet action()}
    {#if items}
      <div class="actions">
        {#if changes}<small>{changes} {app.t(changes === 1 ? 'cambio sin guardar' : 'cambios sin guardar', changes === 1 ? 'unsaved change' : 'unsaved changes')}</small>{/if}
        <button type="button" class="btn" disabled={!changes} onclick={discard}>{app.t('Descartar cambios', 'Discard changes')}</button>
        <button type="button" class="btn primary" disabled={!changes || saving} onclick={save}><Icon name="check" />{app.t('Guardar', 'Save')}</button>
      </div>
    {/if}
  {/snippet}
</Heading>

<div class="notice warn" role="note">
  <Icon name="info" />
  <span><b>{app.t('Modificá estos valores solo si sabés qué hacen:', 'Only change these values if you know what they do:')}</b>
    {app.t('cambiarlos puede producir resultados no deseados.', 'changing them can lead to unwanted results.')}
    <span class="muted">{app.t('Se guardan en ~/.unicorn/unicorn.toml; el unicorn.toml de un proyecto puede pisarlos.', 'They are saved in ~/.unicorn/unicorn.toml; a project unicorn.toml can override them.')}</span></span>
</div>

<Tabs bind:value={tab} tabs={[
  { id: 'search', icon: 'search', label: app.t('Búsqueda y lectura', 'Search and reading') },
  { id: 'web', icon: 'globe', label: 'Web' },
  { id: 'memory', icon: 'brain', label: app.t('Memoria', 'Memory') },
]} />

{#snippet row(s: Setting, locked = false)}
  {@const text = texts[s.key]}
  {@const v = value(s)}
  {@const modified = !same(v, s.default as Value)}
  <div class="listrow setting" class:wide={s.kind === 'globs'}>
    <div class="body">
      <h3 title={tip(s)}>{text ? app.t(text[0], text[1]) : s.key}
        {#if modified}<span class="tag">{app.t('cambiado', 'changed')}</span>{/if}</h3>
      <p>{text ? app.t(text[2], text[3]) : ''}</p>
      <p class="key mono">{s.key}</p>
    </div>
    <div class="control" class:bad={outside(s)}>
      {#if s.kind === 'globs'}
        <textarea rows="3" aria-label={s.key} placeholder="dist/&#10;*.min.js" value={(v as string[]).join('\n')} disabled={locked}
          onchange={(e) => setGlobs(s, e.currentTarget.value)}></textarea>
      {:else if slider(s)}
        <input type="range" aria-label={s.key} min={s.min} max={s.max} step={step(s)} value={v as number} disabled={locked}
          oninput={(e) => setNumber(s, e.currentTarget.value)} />
        <output>{sliderText(s, v as number)}</output>
      {:else}
        <input type="number" aria-label={s.key} min={shown(s, s.min)} max={shown(s, s.max)} step={step(s)} value={shown(s, v as number)} disabled={locked}
          oninput={(e) => setNumber(s, e.currentTarget.value)} />
        <span class="unit">{app.t(...units[s.unit] ?? ['', ''])}</span>
      {/if}
      <button type="button" class="btn small" disabled={!modified || locked} title={app.t('Volver al valor por defecto', 'Back to the default')}
        aria-label={app.t('Restablecer', 'Restore')} onclick={() => resetOne(s)}>
        <Icon name="refresh" />
      </button>
    </div>
  </div>
{/snippet}

{#snippet choice(key: 'interval', title: [string, string], text: [string, string], options: number[], unit: string)}
  {@const id = `s-${key}`}
  <div class="listrow setting">
    <div class="body">
      <label for={id}><h3>{app.t(...title)}</h3></label>
      <p>{app.t(...text)}</p>
    </div>
    <div class="control">
      <select {id} class="inline" value={sessionsValue(key) ?? 0} disabled={!sessionsOn} onchange={(e) => (sessionsDraft[key] = Number(e.currentTarget.value))}>
        {#each options as o}<option value={o}>{o} {unit}</option>{/each}
      </select>
    </div>
  </div>
{/snippet}

{#snippet numberRow(key: 'budget', range: { min: number; max: number }, title: [string, string], text: [string, string], unit: string)}
  {@const id = `s-${key}`}
  {@const v = sessionsValue(key) ?? 0}
  <div class="listrow setting">
    <div class="body">
      <label for={id}><h3>{app.t(...title)}</h3></label>
      <p>{app.t(...text)}</p>
    </div>
    <div class="control" class:bad={!Number.isInteger(v) || v < range.min || v > range.max}>
      <input {id} type="number" min={range.min} max={range.max} step="1" value={v} disabled={!sessionsOn}
        oninput={(e) => (sessionsDraft[key] = Number(e.currentTarget.value))} />
      <span class="unit">{unit}</span>
    </div>
  </div>
{/snippet}

{#snippet toggleRow(key: 'whileAway', configKey: string, title: [string, string], text: [string, string])}
  <div class="listrow setting">
    <div class="body">
      <h3>{app.t(...title)}</h3>
      <p>{app.t(...text)}</p>
      <p class="key mono">{configKey}</p>
    </div>
    <div class="control">
      <Toggle on={sessionsValue(key) ?? true} label={configKey} disabled={!sessionsOn} onchange={(on) => (sessionsDraft[key] = on)} />
    </div>
  </div>
{/snippet}

{#if loadError}
  <div class="notice error" role="alert"><Icon name="info" /><span>{loadError}</span></div>
  <div class="foot right"><button type="button" class="btn danger" onclick={askResetAll}><Icon name="refresh" />{app.t('Restablecer todo', 'Restore all')}</button></div>
{:else if !items}
  <p class="muted">{app.t('Cargando…', 'Loading…')}</p>
{:else if tab === 'memory'}
  <div class="groups">
    <section class="glass card">
      <h2><Icon name="folder" />{app.t('Memoria de archivos', 'File memory')}</h2>
      <p class="lead">{app.t('Qué archivos se usan juntos, aprendido de Git y del uso. Siempre activa.', 'Which files are used together, learned from Git and use. Always on.')}</p>
      <div class="list">
        {#each memoryGroup('files') as s (s.key)}{@render row(s)}{/each}
      </div>
    </section>

    <section class="glass card" class:off={!sessionsOn}>
      <h2><Icon name="brain" />{app.t('Memoria de sesiones', 'Session memory')}</h2>
      <p class="lead">{app.t('Notas de tus conversaciones con los agentes, que se consultan con unicorn recall. Opcional.', 'Notes from your conversations with the agents, looked up with unicorn recall. Optional.')}</p>
      {#if !sessionsOn}
        <div class="notice"><Icon name="info" /><span>{app.t('Activá la memoria de sesiones en Memorias › Sesiones para ajustarla.', 'Turn session memory on in Memories › Sessions to tune it.')}
          <button type="button" class="link" onclick={() => app.requestPage('memory', 'sessions')}>{app.t('Ir a Memorias', 'Go to Memories')}</button></span></div>
      {/if}
      <div class="list">
        {@render choice('interval', ['Cada cuánto procesa', 'How often it runs'], ['Cada cuántos minutos se procesan las conversaciones que quedaron quietas.', 'Every how many minutes the conversations that went quiet are processed.'],
          SESSION_INTERVALS, 'min')}
        {@render numberRow('budget', SESSION_BUDGET, ['Tope de espacio', 'Space limit'], ['Cuánto pueden ocupar las notas. Al pasar el 90 % se olvida primero lo menos usado.', 'How much the notes may take. Past 90%, the least used goes first.'],
          'MB')}
        {@render toggleRow('whileAway', 'sessions.while_away', ['Seguir procesando cuando no uso la PC', 'Keep processing while I am away'],
          ['Si la PC lleva 10 minutos sin uso y está enchufada, sigue con lo pendiente sin esperar a la próxima corrida. Al volver, termina el bloque en curso y se detiene.',
            'If the PC has been unused for 10 minutes and is plugged in, it keeps going with what is pending instead of waiting for the next run. When you are back, it finishes the current block and stops.'])}
        {#each memoryGroup('recall') as s (s.key)}{@render row(s, !sessionsOn)}{/each}
      </div>
    </section>

    <section class="glass card" class:off={!sessionsOn}>
      <h2><Icon name="globe" />{app.t('Sesiones Cloud', 'Cloud Sessions')}</h2>
      <p class="lead">{app.t('Los proveedores gratuitos que procesan antes que el modelo local. Se activan en Memorias › Sesiones Cloud.', 'The free providers that work before the local model. They are turned on in Memories › Cloud Sessions.')}</p>
      <div class="list">
        {#each memoryGroup('cloud') as s (s.key)}{@render row(s, !sessionsOn)}{/each}
      </div>
    </section>

    {#if sessionsOn}
      <LlamaArgs />
    {:else}
      <section class="glass card off">
        <h2><Icon name="terminal" />llama-server</h2>
        <p class="lead">{app.t('El motor local de la memoria de sesiones. Se ajusta con ella activa.', 'The local engine of session memory. It is tuned with it turned on.')}</p>
      </section>
    {/if}
  </div>

  <div class="foot right">
    <button type="button" class="btn danger" onclick={askResetAll}><Icon name="refresh" />{app.t('Restablecer todo', 'Restore all')}</button>
  </div>
{:else}
  <div class="groups">
    {#each grouped as [group, settings] (group)}
      {@const [es, en, icon] = groups[group] ?? [group, group, 'settings']}
      <section class="glass card">
        <h2><Icon name={icon} />{app.t(es, en)}</h2>
        <div class="list">
          {#each settings as s (s.key)}{@render row(s)}{/each}
        </div>
      </section>
    {/each}
  </div>

  <div class="foot right">
    <button type="button" class="btn danger" onclick={askResetAll}><Icon name="refresh" />{app.t('Restablecer todo', 'Restore all')}</button>
  </div>
{/if}

<ConfirmDialog bind:request={confirm} />

<style>
  .notice.warn { background: #fbf0dc; border-color: #f1dcae; color: #7a5810; align-items: flex-start }
  .notice.warn .muted { display: block; margin-top: 3px; color: inherit; opacity: .8 }
  :global(.dark) .notice.warn { background: #4a3c1c; border-color: #6d5a2c; color: #f1d08b }
  .groups { display: grid; gap: 14px }
  .lead { margin: -4px 0 8px; color: var(--muted) }
  .off h2, .off .lead, .off .list { opacity: .55 }
  h2 { display: flex; align-items: center; gap: 9px }
  h2 :global(svg) { width: 18px; color: var(--deep) }
  h3 { cursor: help; display: flex; align-items: center; gap: 8px }
  .setting { align-items: flex-start }
  .setting.wide { flex-wrap: wrap }
  .setting.wide .control { width: 100% }
  .key { color: var(--muted); font-size: 11px; opacity: 0; transition: opacity .15s }
  .setting:hover .key, .setting:focus-within .key { opacity: 1 }
  .control { display: flex; align-items: center; gap: 8px; flex: none }
  .control input[type='number'] { width: 110px; border: 1px solid var(--line); border-radius: 10px; padding: 7px 10px; background: #ffffffa0; text-align: right }
  .control input[type='range'] { width: 140px; accent-color: var(--deep) }
  .control output { width: 36px; font: 12px ui-monospace, monospace }
  .control textarea { flex: 1; border: 1px solid var(--line); border-radius: 10px; padding: 8px 10px; background: #ffffffa0; font: 12px/1.6 ui-monospace, monospace; resize: vertical }
  .control.bad input, .control.bad textarea { border-color: var(--red); outline-color: var(--red) }
  .unit { width: 70px; font-size: 12px; color: var(--muted) }
  :global(.dark) .control input[type='number'], :global(.dark) .control textarea { background: #242a2c; border-color: #3d4946 }
  .actions { display: flex; align-items: center; gap: 10px; flex: none }
  .actions small { color: var(--muted) }
  .muted { color: var(--muted) }
</style>
