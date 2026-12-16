<script lang="ts" generics="P extends Project">
  // La lista de proyectos de una memoria (archivos o sesiones): se filtra, se marcan varios con el
  // ícono de la fila y se excluyen, incluyen o eliminan juntos. Qué se guarda de cada uno y cómo se
  // cambia lo pone la vista; las acciones devuelven si salieron bien y, si no, lo marcado queda.
  import { app, fmt } from '../lib/app.svelte'
  import { ProjectSelection, type Project } from '../lib/projects.svelte'
  import ConfirmDialog, { type Confirmation } from './ConfirmDialog.svelte'
  import Icon from './Icon.svelte'

  let { projects, disabled, empty = '', openLabel, excludedText, detail, onopen, onexclude, onforget }: {
    projects: P[]
    disabled: boolean
    empty?: string
    openLabel: string
    excludedText: string
    detail: (project: P) => string
    onopen: (root: string) => void
    onexclude: (roots: string[], excluded: boolean) => Promise<boolean>
    onforget: (roots: string[]) => Promise<boolean>
  } = $props()

  const selection = new ProjectSelection(() => projects)
  let confirm = $state<Confirmation | null>(null)

  const roots = (list: P[]) => list.map((p) => p.root)
  const count = (n: number) => (n ? ` (${fmt.num(n)})` : '')

  async function run(action: () => Promise<boolean>) {
    if (await action()) selection.clear()
  }

  function exclude() {
    const chosen = roots(selection.switchable)
    if (selection.including) return run(() => onexclude(chosen, false))
    confirm = {
      title: app.t('¿Excluir estos proyectos?', 'Exclude these projects?'),
      text: app.t('Se borra lo guardado de cada uno y no se guarda nada más hasta que los vuelvas a incluir.', 'What was saved for each one is deleted, and nothing else is saved until you include them again.'),
      items: chosen,
      label: app.t('Excluir', 'Exclude') + count(chosen.length),
      action: () => run(() => onexclude(chosen, true)),
    }
  }

  function forget() {
    const chosen = roots(selection.marked)
    confirm = {
      title: app.t('¿Eliminar estos proyectos?', 'Delete these projects?'),
      text: app.t('Se borra lo guardado de cada uno. Los excluidos dejan de estarlo. Pueden volver a aparecer con actividad nueva.', 'What was saved for each one is deleted. Excluded ones stop being excluded. They can show up again with new activity.'),
      items: chosen,
      label: app.t('Eliminar', 'Delete') + count(chosen.length),
      action: () => run(() => onforget(chosen)),
    }
  }
</script>

<div class="glass card">
  <div class="head">
    <h2>{app.t('Proyectos', 'Projects')}</h2>
    {#if projects.length}
      <div class="tools">
        <button type="button" class="btn small" disabled={!selection.visible.length} onclick={() => selection.toggleVisible()}>
          {selection.allVisible ? app.t('Desmarcar todos', 'Unselect all') : app.t('Marcar todos', 'Select all')}
        </button>
        <button type="button" class="btn small" disabled={disabled || !selection.switchable.length} onclick={exclude}>
          {(selection.including ? app.t('Incluir', 'Include') : app.t('Excluir', 'Exclude')) + count(selection.switchable.length)}
        </button>
        <button type="button" class="btn small danger" disabled={disabled || !selection.marked.length} onclick={forget}
          aria-label={app.t('Eliminar marcados', 'Delete selected') + count(selection.marked.length)} title={app.t('Eliminar marcados', 'Delete selected')}>
          <Icon name="trash" />{#if selection.marked.length}({fmt.num(selection.marked.length)}){/if}
        </button>
        <input class="search" type="search" placeholder={app.t('Filtrar proyectos', 'Filter projects')} aria-label={app.t('Filtrar proyectos', 'Filter projects')} bind:value={selection.query} />
      </div>
    {/if}
  </div>
  {#if !projects.length}
    <p>{empty}</p>
  {:else if !selection.visible.length}
    <p>{app.t('Ningún proyecto coincide.', 'No project matches.')}</p>
  {/if}
  <div class="list">
    {#each selection.visible as p (p.root)}
      {@const marked = selection.has(p.root)}
      <div class="listrow">
        <button type="button" class="tile-icon mark-row" class:marked role="checkbox" aria-checked={marked}
          aria-label={app.t(`Marcar ${p.root}`, `Select ${p.root}`)} title={marked ? app.t('Desmarcar', 'Unselect') : app.t('Marcar', 'Select')}
          onclick={() => selection.toggle(p.root)}><Icon name={marked ? 'check' : 'folder'} /></button>
        <div class="body">
          <h3 class="mono">{p.root}</h3>
          <p>{p.excluded ? excludedText : detail(p)}</p>
        </div>
        {#if !p.excluded}<button type="button" class="btn small" onclick={() => onopen(p.root)}><Icon name="search" />{openLabel}</button>{/if}
      </div>
    {/each}
  </div>
</div>

<ConfirmDialog bind:request={confirm} />

<style>
  .head, .tools { display: flex; align-items: center; flex-wrap: wrap; gap: 10px }
  .head { justify-content: space-between; margin-bottom: 10px }
  .tools { gap: 8px }
  .tools .search { width: 220px; padding: 6px 10px; font-size: 12px }
  .mark-row { padding: 0 }
  .mark-row:hover { box-shadow: inset 0 0 0 2px #31bfa2 }
  .mark-row.marked { background: #31bfa2; color: #fff }
</style>
