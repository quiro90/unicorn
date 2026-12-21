<script lang="ts">
  // Opciones avanzadas: cuánto devuelve Unicorn, cuánto ruido entra en cada búsqueda y qué modelos
  // usa. Las claves, pestañas, grupos, rangos y valores por defecto vienen de Rust
  // (`unicorn settings`); la pestaña Modelos es del Manager. Los textos están en
  // lib/advanced/labels.ts, y lo editado hasta Guardar, en lib/advanced/draft.svelte.ts.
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
  import { globs, groupsOf, outside, same, slider, tip, unit } from '../lib/advanced/values'
  import BlinkModels from '../components/BlinkModels.svelte'

  const TABS = ['output', 'files', 'models'] as const
  type Tab = (typeof TABS)[number]

  let tab = $state<Tab>(app.takeTab(TABS, 'output'))
  let confirm = $state<Confirmation | null>(null)
  const edit = new AdvancedDraft({ service: ManagerService, t: app.t, say: (text, error) => app.say(text, error) })
  const grouped = $derived(groupsOf((edit.items ?? []).filter((s) => s.tab === tab)))

  edit.load()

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
      text: app.t('Todas las opciones avanzadas vuelven a su valor por defecto. El resto de unicorn.toml no se toca.', 'Every advanced option goes back to its default. The rest of unicorn.toml is kept.'),
      label: app.t('Restablecer todo', 'Restore all'),
      action: () => reset([]),
    }
  }
</script>

<Heading eyebrow={app.t('Ajustes finos', 'Fine tuning')} title={app.t('Avanzado', 'Advanced')}
  text={app.t('Cuánto devuelve Unicorn, cuánto ruido entra en cada búsqueda y qué modelos usa. Pasá el mouse sobre un nombre para ver la clave, el rango y el valor por defecto.', 'How much Unicorn returns, how much noise gets into each search and which models it uses. Hover a name to see the key, the range and the default.')}>
  {#snippet action()}
    {#if edit.items && tab !== 'models'}
      <div class="actions">
        {#if edit.changes}<small>{edit.changes} {app.t(edit.changes === 1 ? 'cambio sin guardar' : 'cambios sin guardar', edit.changes === 1 ? 'unsaved change' : 'unsaved changes')}</small>{/if}
        <button type="button" class="btn" disabled={!edit.changes} onclick={() => edit.discard()}>{app.t('Descartar cambios', 'Discard changes')}</button>
        <button type="button" class="btn primary" disabled={!edit.changes || edit.saving} onclick={() => edit.save()}><Icon name="check" />{app.t('Guardar', 'Save')}</button>
      </div>
    {/if}
  {/snippet}
</Heading>

{#if tab !== 'models'}
<div class="notice warn" role="note">
  <Icon name="info" />
  <span><b>{app.t('Modificá estos valores solo si sabés qué hacen:', 'Only change these values if you know what they do:')}</b>
    {app.t('cambiarlos puede producir resultados no deseados.', 'changing them can lead to unwanted results.')}
    <span class="muted">{app.t('Se guardan en ~/.unicorn/unicorn.toml; el unicorn.toml de un proyecto puede pisarlos.', 'They are saved in ~/.unicorn/unicorn.toml; a project unicorn.toml can override them.')}</span></span>
</div>
{/if}

<Tabs bind:value={tab} tabs={[
  { id: 'output', icon: 'terminal', label: app.t('Salida', 'Output') },
  { id: 'files', icon: 'search', label: app.t('Archivos y búsqueda', 'Files and search') },
  { id: 'models', icon: 'database', label: app.t('Modelos', 'Models') },
]} />

{#snippet row(s: Setting)}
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
        <textarea rows="3" aria-label={s.key} placeholder="dist/&#10;*.min.js" value={(v as string[]).join('\n')}
          onchange={(e) => edit.set(s, globs(e.currentTarget.value))}></textarea>
      {:else if slider(s)}
        <input type="range" aria-label={s.key} min={s.min} max={s.max} step={s.step} value={v as number}
          oninput={(e) => edit.set(s, Number(e.currentTarget.value))} />
        <output>{(v as number).toFixed(2)}</output>
      {:else}
        <input type="number" aria-label={s.key} min={s.min} max={s.max} step={s.step} value={v as number}
          oninput={(e) => edit.set(s, Number(e.currentTarget.value))} />
        <span class="unit">{unit(s, app.t)}</span>
      {/if}
      <button type="button" class="btn small" disabled={!modified} title={app.t('Volver al valor por defecto', 'Back to the default')}
        aria-label={app.t('Restablecer', 'Restore')} onclick={() => resetOne(s)}>
        <Icon name="refresh" />
      </button>
    </div>
  </div>
{/snippet}

{#if tab === 'models'}
  <BlinkModels />
{:else if edit.loadError}
  <div class="notice error" role="alert"><Icon name="info" /><span>{edit.loadError}</span></div>
  <div class="foot right"><button type="button" class="btn danger" onclick={askResetAll}><Icon name="refresh" />{app.t('Restablecer todo', 'Restore all')}</button></div>
{:else if !edit.items}
  <p class="muted">{app.t('Cargando…', 'Loading…')}</p>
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
