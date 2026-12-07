<script lang="ts">
  // Opciones avanzadas: cuánto devuelve Unicorn y cuánto ruido entra. Las claves, rangos y
  // valores por defecto vienen de Rust (`unicorn settings`); acá solo están los textos de cada
  // una. Los cambios quedan en borrador hasta Guardar, y Rust los valida antes de escribir.
  import { SvelteMap } from 'svelte/reactivity'
  import { app, errorText } from '../lib/app.svelte'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { Setting } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { IconName } from '../lib/icons'
  import Heading from './Heading.svelte'
  import Icon from '../components/Icon.svelte'
  import Modal from '../components/Modal.svelte'
  import LlamaArgs from './LlamaArgs.svelte'

  type Value = number | string[]
  type Tab = 'search' | 'web' | 'llama'

  let items = $state<Setting[] | null>(null)
  let loadError = $state('')
  let tab = $state<Tab>('search')
  let saving = $state(false)
  let confirmReset = $state(false)
  // la pestaña llama-server se ve siempre, pero solo se abre con la memoria de sesiones activa
  let sessionsOn = $state(false)
  // lo editado sin guardar, por clave
  const draft = new SvelteMap<string, Value>()

  // título y descripción breve de cada clave: qué hace y en qué afecta
  const texts: Record<string, [string, string, string, string]> = {
    'output.max_candidates': ['Resultados con contenido', 'Results with content', 'Cuántos resultados se muestran con su código o texto. Más da contexto; menos, respuestas más cortas.', 'How many results are shown with their code or text. More gives context; fewer, shorter answers.'],
    'output.content_tokens': ['Espacio para los mejores', 'Room for the best results', 'Tokens para los resultados de alta relevancia. Más muestra fragmentos más largos.', 'Tokens for the high-relevance results. More shows longer fragments.'],
    'output.total_tokens': ['Tope de la respuesta', 'Answer limit', 'Tokens de toda la salida, incluida la lista de baja relevancia. Tiene que ser mayor o igual que el espacio para los mejores.', 'Tokens for the whole output, low-relevance list included. Must be at least the room for the best results.'],
    'output.related_tokens': ['Espacio para «related»', 'Room for “related”', 'Tokens del anexo con definiciones que usa el código mostrado. 0 lo apaga.', 'Tokens for the annex with definitions used by the shown code. 0 turns it off.'],
    'output.related_max': ['Definiciones relacionadas', 'Related definitions', 'Cuántas definiciones puede sumar el anexo «related». 0 lo apaga.', 'How many definitions the “related” annex can add. 0 turns it off.'],
    'output.often_used_max': ['Archivos «often used with»', '“Often used with” files', 'Cuántos archivos sugiere la memoria de archivos después de una búsqueda. 0 apaga la sugerencia.', 'How many files the file memory suggests after a search. 0 turns it off.'],
    'search.test_weight': ['Peso de los tests', 'Weight of tests', 'Cuánto cuentan los archivos de tests frente al código. 1 = igual que el resto; menos, aparecen más abajo.', 'How much test files count against code. 1 = same as the rest; lower, they rank further down.'],
    'search.noise_weight': ['Peso del ruido', 'Weight of noise', 'Cuánto cuentan los archivos generados, vendorizados y lockfiles. 1 = igual que el resto.', 'How much generated, vendored and lock files count. 1 = same as the rest.'],
    'search.docs_weight': ['Peso de la documentación', 'Weight of docs', 'Cuánto cuenta la documentación cuando se busca código. 1 = igual que el código.', 'How much documentation counts when searching code. 1 = same as code.'],
    'search.omit_unrelated_from': ['Omitir lo que no tiene relación', 'Omit what is unrelated', 'Desde cuántos archivos sin relación con las palabras buscadas se dejan afuera. Más alto, se omite menos.', 'From how many files unrelated to the searched words they are left out. Higher, less is omitted.'],
    'search.max_files': ['Archivos que se ordenan', 'Files that get ranked', 'Cuántos archivos de la salida se ordenan por relevancia; el resto queda en el orden de la herramienta. Más es más lento.', 'How many output files are ranked by relevance; the rest keep the tool order. More is slower.'],
    'search.exclude': ['Exclusiones', 'Exclusions', 'Rutas que nunca se muestran, una por línea, con la sintaxis de .gitignore (dist/, *.min.js). Leer un archivo por nombre no se filtra.', 'Paths that are never shown, one per line, with .gitignore syntax (dist/, *.min.js). Reading a file by name is not filtered.'],
    'recall.topics': ['Temas de recall', 'Recall topics', 'Cuántos temas devuelve unicorn recall de la memoria de sesiones.', 'How many topics unicorn recall returns from session memory.'],
    'recall.tokens': ['Tope de recall', 'Recall limit', 'Tokens de la respuesta de unicorn recall, repartidos entre los temas.', 'Tokens of the unicorn recall answer, shared among the topics.'],
    'run.max_lines': ['Líneas que se leen', 'Lines that are read', 'Cuántas líneas de la salida de la herramienta se leen; el resto se corta.', 'How many lines of the tool output are read; the rest is cut.'],
    'run.timeout_secs': ['Tiempo de la herramienta', 'Tool time limit', 'Segundos que puede tardar rg, find o cat antes de cortarse.', 'Seconds rg, find or cat may take before being cut.'],
    'strikes.empty': ['Búsquedas vacías antes de parar', 'Empty searches before stopping', 'Búsquedas parecidas sin resultados antes de pedirle al agente que cambie de enfoque.', 'Similar searches without results before asking the agent to change approach.'],
    'strikes.weak': ['Búsquedas flojas antes de parar', 'Weak searches before stopping', 'Búsquedas parecidas con resultados flojos antes de pedirle al agente que cambie de enfoque.', 'Similar searches with weak results before asking the agent to change approach.'],
    'semantic.candidates': ['Candidatos por significado', 'Candidates by meaning', 'Cuántos candidatos reordena Blink por significado en cada ventana. Más es más preciso y más lento.', 'How many candidates Blink reorders by meaning per window. More is more precise and slower.'],
    'semantic.timeout_secs': ['Tiempo de la etapa semántica', 'Semantic step time limit', 'Segundos antes de seguir solo con el orden léxico.', 'Seconds before continuing with lexical order only.'],
    'semantic.idle_minutes': ['Modelos en memoria', 'Models kept in memory', 'Minutos que los modelos quedan cargados después de la última búsqueda (~330 MB). 0 los carga en cada búsqueda.', 'Minutes the models stay loaded after the last search (~330 MB). 0 loads them on every search.'],
    'web.top': ['Resultados con extracto', 'Results with excerpt', 'Resultados web que se muestran con un extracto de la página.', 'Web results shown with an excerpt of the page.'],
    'web.suggestions': ['Resultados en una línea', 'One-line results', 'Resultados web extra que se muestran solo con título y enlace.', 'Extra web results shown with title and link only.'],
    'web.content_tokens': ['Texto de una página', 'Text of a page', 'Tokens del texto de una página o de los extractos de una búsqueda.', 'Tokens of the text of a page or of the excerpts of a search.'],
    'web.footer_tokens': ['Pie de la respuesta web', 'Web answer footer', 'Tokens para lo omitido y los enlaces relacionados. 0 lo apaga.', 'Tokens for what was omitted and related links. 0 turns it off.'],
    'web.answer_tokens': ['Respuesta de una API', 'API answer', 'Tokens de la respuesta de una API inteligente, cuando hay clave.', 'Tokens of a smart API answer, when there is a key.'],
    'web.answer_top': ['Fuentes con extracto', 'Sources with excerpt', 'Con respuesta de API: resultados que también se muestran con extracto.', 'With an API answer: results also shown with an excerpt.'],
    'web.answer_suggestions': ['Fuentes en una línea', 'One-line sources', 'Con respuesta de API: resultados extra solo con título y enlace.', 'With an API answer: extra results with title and link only.'],
    'web.answer_content_tokens': ['Extractos junto a la API', 'Excerpts next to the API', 'Con respuesta de API: tokens de los extractos de las fuentes.', 'With an API answer: tokens of the source excerpts.'],
    'web.candidates': ['Candidatos por fuente', 'Candidates per source', 'Cuántos resultados se piden a cada fuente web antes de ordenarlos.', 'How many results are requested from each web source before ranking.'],
    'web.timeout_secs': ['Tiempo por fuente', 'Time per source', 'Segundos que se espera a cada fuente web.', 'Seconds to wait for each web source.'],
    'web.page_bytes': ['Tamaño de una página', 'Page size', 'Cuánto se descarga de una página como mucho.', 'How much of a page is downloaded at most.'],
  }

  const groups: Record<string, [string, string, IconName]> = {
    output: ['Salida', 'Output', 'terminal'],
    noise: ['Ruido y relevancia', 'Noise and relevance', 'search'],
    exclude: ['Exclusiones', 'Exclusions', 'folder'],
    extras: ['Anexos', 'Annexes', 'link'],
    recall: ['Memoria de sesiones', 'Session memory', 'brain'],
    semantic: ['Motor semántico', 'Semantic engine', 'spark'],
    run: ['Ejecución', 'Execution', 'clock'],
    strikes: ['Búsquedas sin resultado', 'Searches without results', 'refresh'],
    web: ['Búsqueda web', 'Web search', 'globe'],
    answers: ['Con API inteligente', 'With a smart API', 'key'],
    sources: ['Fuentes', 'Sources', 'database'],
  }

  const units: Record<string, [string, string]> = {
    tokens: ['tokens', 'tokens'], results: ['resultados', 'results'], files: ['archivos', 'files'], lines: ['líneas', 'lines'],
    secs: ['s', 's'], minutes: ['min', 'min'], bytes: ['KB', 'KB'], searches: ['búsquedas', 'searches'], weight: ['', ''],
  }

  // los bytes se muestran en KB: 1048576 es más difícil de leer que 1024
  const shown = (s: Setting, v: number) => (s.unit === 'bytes' ? v / 1024 : v)
  const stored = (s: Setting, v: number) => (s.unit === 'bytes' ? Math.round(v * 1024) : v)
  const step = (s: Setting) => (s.unit === 'weight' ? 0.05 : s.kind === 'float' ? 0.5 : s.unit === 'bytes' ? 64 : 1)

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

  load()
  ManagerService.SessionsStatus().then((s) => (sessionsOn = !!s.enabled)).catch(() => (sessionsOn = false))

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

  // save devuelve si quedó guardado: el aviso de cambios sin guardar sigue solo en ese caso
  async function save(): Promise<boolean> {
    if (pending.length === 0) return true
    if (saving) return false
    saving = true
    try {
      await ManagerService.SetAdvanced(Object.fromEntries(pending))
      app.say(app.t('Guardado en unicorn.toml', 'Saved to unicorn.toml'))
      await load()
      return true
    } catch (err) {
      app.say(errorText(err), true)
      return false
    } finally {
      saving = false
    }
  }

  // el borrador vive en esta página: al salir o cerrar con algo pendiente, la app pregunta
  $effect(() => {
    app.guard = { dirty: () => pending.length > 0, save, discard: () => draft.clear() }
    return () => (app.guard = null)
  })

  // vuelve una clave a su valor por defecto: descarta el borrador y, si estaba guardada, la saca
  // del archivo
  function resetOne(s: Setting) {
    draft.delete(s.key)
    if (!same(s.value as Value, s.default as Value)) reset([s.key])
  }

  async function reset(keys: string[]) {
    confirmReset = false
    try {
      await ManagerService.ResetAdvanced(keys)
      app.say(app.t('Valores por defecto restablecidos', 'Defaults restored'))
      await load()
    } catch (err) {
      app.say(errorText(err), true)
    }
  }
</script>

<Heading eyebrow={app.t('Ajustes finos', 'Fine tuning')} title={app.t('Avanzado', 'Advanced')}
  text={app.t('Cuánto devuelve Unicorn y cuánto ruido entra en cada búsqueda. Pasá el mouse sobre un nombre para ver la clave, el rango y el valor por defecto.', 'How much Unicorn returns and how much noise gets into each search. Hover a name to see the key, the range and the default.')}>
  {#snippet action()}
    {#if tab !== 'llama' && items}
      <div class="actions">
        {#if pending.length}<small>{pending.length} {app.t(pending.length === 1 ? 'cambio sin guardar' : 'cambios sin guardar', pending.length === 1 ? 'unsaved change' : 'unsaved changes')}</small>{/if}
        <button type="button" class="btn" disabled={!pending.length} onclick={() => draft.clear()}>{app.t('Descartar cambios', 'Discard changes')}</button>
        <button type="button" class="btn primary" disabled={!pending.length || saving} onclick={save}><Icon name="check" />{app.t('Guardar', 'Save')}</button>
      </div>
    {/if}
  {/snippet}
</Heading>

{#if tab !== 'llama'}
<div class="notice warn" role="note">
  <Icon name="info" />
  <span><b>{app.t('Modificá estos valores solo si sabés qué hacen:', 'Only change these values if you know what they do:')}</b>
    {app.t('cambiarlos puede producir resultados no deseados.', 'changing them can lead to unwanted results.')}
    <span class="muted">{app.t('Se guardan en ~/.unicorn/unicorn.toml; el unicorn.toml de un proyecto puede pisarlos.', 'They are saved in ~/.unicorn/unicorn.toml; a project unicorn.toml can override them.')}</span></span>
</div>
{/if}

<div class="tabs" role="tablist">
  <button type="button" role="tab" aria-selected={tab === 'search'} class:active={tab === 'search'} onclick={() => (tab = 'search')}>
    <Icon name="search" />{app.t('Búsqueda y lectura', 'Search and reading')}
  </button>
  <button type="button" role="tab" aria-selected={tab === 'web'} class:active={tab === 'web'} onclick={() => (tab = 'web')}>
    <Icon name="globe" />Web
  </button>
  <!-- un botón deshabilitado no recibe el mouse: el aviso va en su contenedor -->
  <span title={sessionsOn ? '' : app.t('Activá la memoria de sesiones en Memorias › Sesiones para ajustar llama-server', 'Turn session memory on in Memories › Sessions to tune llama-server')}>
    <button type="button" role="tab" aria-selected={tab === 'llama'} class:active={tab === 'llama'} disabled={!sessionsOn} onclick={() => (tab = 'llama')}>
      <Icon name="terminal" />llama-server
    </button>
  </span>
</div>

{#if tab === 'llama'}
  <LlamaArgs />
{:else if loadError}
  <div class="notice error" role="alert"><Icon name="info" /><span>{loadError}</span></div>
  <div class="foot right"><button type="button" class="btn danger" onclick={() => (confirmReset = true)}><Icon name="refresh" />{app.t('Restablecer todo', 'Restore all')}</button></div>
{:else if !items}
  <p class="muted">{app.t('Cargando…', 'Loading…')}</p>
{:else}
  <div class="groups">
    {#each grouped as [group, settings] (group)}
      {@const [es, en, icon] = groups[group] ?? [group, group, 'settings']}
      <section class="glass card">
        <h2><Icon name={icon} />{app.t(es, en)}</h2>
        <div class="list">
          {#each settings as s (s.key)}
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
                  <textarea rows="3" aria-label={s.key} placeholder="dist/&#10;*.min.js" value={(v as string[]).join('\n')}
                    onchange={(e) => setGlobs(s, e.currentTarget.value)}></textarea>
                {:else if s.unit === 'weight'}
                  <input type="range" aria-label={s.key} min={s.min} max={s.max} step={step(s)} value={v as number}
                    oninput={(e) => setNumber(s, e.currentTarget.value)} />
                  <output>{(v as number).toFixed(2)}</output>
                {:else}
                  <input type="number" aria-label={s.key} min={shown(s, s.min)} max={shown(s, s.max)} step={step(s)} value={shown(s, v as number)}
                    oninput={(e) => setNumber(s, e.currentTarget.value)} />
                  <span class="unit">{app.t(...units[s.unit] ?? ['', ''])}</span>
                {/if}
                <button type="button" class="btn small" disabled={!modified} title={app.t('Volver al valor por defecto', 'Back to the default')}
                  aria-label={app.t('Restablecer', 'Restore')} onclick={() => resetOne(s)}>
                  <Icon name="refresh" />
                </button>
              </div>
            </div>
          {/each}
        </div>
      </section>
    {/each}
  </div>

  <div class="foot right">
    <button type="button" class="btn danger" onclick={() => (confirmReset = true)}><Icon name="refresh" />{app.t('Restablecer todo', 'Restore all')}</button>
  </div>
{/if}

{#if confirmReset}
  <Modal title={app.t('¿Restablecer todo?', 'Restore everything?')} onclose={() => (confirmReset = false)}>
    <p>{app.t('Todas las opciones avanzadas vuelven a su valor por defecto. El resto de unicorn.toml no se toca.', 'Every advanced option goes back to its default. The rest of unicorn.toml is kept.')}</p>
    {#snippet actions()}
      <button type="button" class="btn" onclick={() => (confirmReset = false)}>{app.t('Cancelar', 'Cancel')}</button>
      <button type="button" class="btn danger" onclick={() => reset([])}><Icon name="refresh" />{app.t('Restablecer todo', 'Restore all')}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .notice.warn { background: #fbf0dc; border-color: #f1dcae; color: #7a5810; align-items: flex-start }
  .notice.warn .muted { display: block; margin-top: 3px; color: inherit; opacity: .8 }
  :global(.dark) .notice.warn { background: #4a3c1c; border-color: #6d5a2c; color: #f1d08b }
  .tabs { display: flex; gap: 8px; margin-bottom: 14px }
  .tabs button { display: inline-flex; align-items: center; gap: 8px; padding: 9px 14px; border-radius: 11px; border: 1px solid var(--line); background: #ffffff70; font-weight: 650; font-size: 13px }
  .tabs button :global(svg) { width: 16px; height: 16px }
  .tabs button.active { background: #d9f5eb; border-color: #bce9db; color: #0b5144 }
  :global(.dark) .tabs button { background: #ffffff10 }
  :global(.dark) .tabs button.active { background: #1f4a40; color: #c7ede1 }
  .tabs button:disabled { opacity: .45; cursor: not-allowed }
  .groups { display: grid; gap: 14px }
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
