<script lang="ts">
  // Opciones avanzadas: cuánto devuelve Unicorn, cuánto ruido entra y cómo trabajan las memorias.
  // Las claves, pestañas, grupos, rangos y valores por defecto vienen de Rust (`unicorn settings`).
  // Los textos están en lib/advanced/labels.ts, y lo editado hasta Guardar, en
  // lib/advanced/draft.svelte.ts. El intervalo y el tope de la memoria de sesiones no están en el
  // catálogo: sus límites vienen en SessionsStatus y entran al mismo borrador.
  import { app } from '../lib/app.svelte'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { Setting } from '../../bindings/github.com/quiro90/unicorn/installer'
  import Heading from './Heading.svelte'
  import Icon from '../components/Icon.svelte'
  import ConfirmDialog, { type Confirmation } from '../components/ConfirmDialog.svelte'
  import Tabs from '../components/Tabs.svelte'
  import { attempt } from '../lib/actions'
  import { AdvancedDraft } from '../lib/advanced/draft.svelte'
  import { groups, texts } from '../lib/advanced/labels'
  import { globs, groupsOf, outside, same, shown, slider, stored, tip, unit } from '../lib/advanced/values'
  import Toggle from '../components/Toggle.svelte'
  import LlamaArgs from './LlamaArgs.svelte'

  const TABS = ['search', 'web', 'memory'] as const
  type Tab = (typeof TABS)[number]

  let tab = $state<Tab>(app.takeTab(TABS, 'search'))
  let confirm = $state<Confirmation | null>(null)
  const edit = new AdvancedDraft({ service: ManagerService, t: app.t, say: (text, error) => app.say(text, error) })
  const sessionsOn = $derived(!!edit.sessions?.enabled)
  const grouped = $derived(groupsOf((edit.items ?? []).filter((s) => s.tab === tab)))
  const memoryGroup = (group: string) => (edit.items ?? []).filter((s) => s.tab === 'memory' && s.group === group)

  edit.load()
  edit.loadSessions()

  // el borrador vive en esta página: al salir o cerrar con algo pendiente, la app pregunta
  $effect(() => {
    app.guard = { dirty: () => edit.changes > 0, save: () => edit.save(), discard: () => edit.discard() }
    return () => (app.guard = null)
  })

  // vuelve una clave a su valor por defecto: descarta el borrador y, si estaba guardada, la saca
  // del archivo
  function resetOne(s: Setting) {
    edit.drop(s.key)
    if (!same(s.value, s.default)) reset([s.key])
  }

  async function reset(keys: string[]) {
    await attempt(() => edit.reset(keys), app.t('Valores por defecto restablecidos', 'Defaults restored'))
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
    {#if edit.items}
      <div class="actions">
        {#if edit.changes}<small>{edit.changes} {app.t(edit.changes === 1 ? 'cambio sin guardar' : 'cambios sin guardar', edit.changes === 1 ? 'unsaved change' : 'unsaved changes')}</small>{/if}
        <button type="button" class="btn" disabled={!edit.changes} onclick={() => edit.discard()}>{app.t('Descartar cambios', 'Discard changes')}</button>
        <button type="button" class="btn primary" disabled={!edit.changes || edit.saving} onclick={() => edit.save()}><Icon name="check" />{app.t('Guardar', 'Save')}</button>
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
  {@const v = edit.value(s)}
  {@const modified = !same(v, s.default)}
  <div class="listrow setting" class:wide={s.kind === 'globs'}>
    <div class="body">
      <h3 title={tip(s, app.t)}>{text ? app.t(text[0], text[1]) : s.key}
        {#if modified}<span class="tag">{app.t('cambiado', 'changed')}</span>{/if}</h3>
      <p>{text ? app.t(text[2], text[3]) : ''}</p>
      <p class="key mono">{s.key}</p>
    </div>
    <div class="control" class:bad={outside(s, v)}>
      {#if s.kind === 'globs'}
        <textarea rows="3" aria-label={s.key} placeholder="dist/&#10;*.min.js" value={(v as string[]).join('\n')} disabled={locked}
          onchange={(e) => edit.set(s, globs(e.currentTarget.value))}></textarea>
      {:else if slider(s)}
        <input type="range" aria-label={s.key} min={s.min} max={s.max} step={shown(s, s.step)} value={v as number} disabled={locked}
          oninput={(e) => edit.set(s, stored(s, Number(e.currentTarget.value)))} />
        <output>{(v as number).toFixed(2)}</output>
      {:else}
        <input type="number" aria-label={s.key} min={shown(s, s.min)} max={shown(s, s.max)} step={shown(s, s.step)} value={shown(s, v as number)} disabled={locked}
          oninput={(e) => edit.set(s, stored(s, Number(e.currentTarget.value)))} />
        <span class="unit">{unit(s, app.t)}</span>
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
      <select {id} class="inline" value={edit.sessionsValue(key) ?? 0} disabled={!sessionsOn} onchange={(e) => edit.setSessions(key, Number(e.currentTarget.value))}>
        {#each options as o}<option value={o}>{o} {unit}</option>{/each}
      </select>
    </div>
  </div>
{/snippet}

{#snippet numberRow(key: 'budget', range: { min: number; max: number } | undefined, title: [string, string], text: [string, string], unit: string)}
  {@const id = `s-${key}`}
  {@const v = edit.sessionsValue(key) ?? 0}
  <div class="listrow setting">
    <div class="body">
      <label for={id}><h3>{app.t(...title)}</h3></label>
      <p>{app.t(...text)}</p>
    </div>
    <div class="control" class:bad={range && (!Number.isInteger(v) || v < range.min || v > range.max)}>
      <input {id} type="number" min={range?.min} max={range?.max} step="1" value={v} disabled={!sessionsOn}
        oninput={(e) => edit.setSessions(key, Number(e.currentTarget.value))} />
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
      <Toggle on={edit.sessionsValue(key) ?? true} label={configKey} disabled={!sessionsOn} onchange={(on) => edit.setSessions(key, on)} />
    </div>
  </div>
{/snippet}

{#if edit.loadError}
  <div class="notice error" role="alert"><Icon name="info" /><span>{edit.loadError}</span></div>
  <div class="foot right"><button type="button" class="btn danger" onclick={askResetAll}><Icon name="refresh" />{app.t('Restablecer todo', 'Restore all')}</button></div>
{:else if !edit.items}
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
          edit.sessions?.intervals ?? [], 'min')}
        {@render numberRow('budget', edit.sessions?.budgetRange, ['Tope de espacio', 'Space limit'], ['Cuánto pueden ocupar las notas. Al pasar el 90 % se olvida primero lo menos usado.', 'How much the notes may take. Past 90%, the least used goes first.'],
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
