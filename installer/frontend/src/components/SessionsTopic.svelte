<script lang="ts">
  // Un tema de la memoria de sesiones con sus notas. Se corrigen el título y las líneas de una
  // nota, una cosa a la vez; lo demás (fechas, fuentes, etiquetas) solo se ve. Las reglas (vacío,
  // largo, qué línea se puede tocar) son del núcleo (`sessions-edit`); acá solo se arma el cambio.
  // Cuándo se guarda y el Deshacer los decide quien lo abre (`onsave`).
  import { app } from '../lib/app.svelte'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { SessionsLineEdit, SessionsNote, SessionsTopicView } from '../../bindings/github.com/quiro90/unicorn/installer'
  import Icon from './Icon.svelte'
  import InlineEdit from './InlineEdit.svelte'
  import Modal from './Modal.svelte'

  let { view, busy, onsave, onforget, onclose }: {
    view: SessionsTopicView
    // una corrida en curso o un cambio esperando su Deshacer: no se edita ni se borra
    busy: boolean
    onsave: (next: SessionsTopicView, commit: () => Promise<unknown>) => void
    onforget: (note: number) => void
    onclose: () => void
  } = $props()

  let editing = $state<{ kind: 'title' } | { kind: 'note'; id: number } | null>(null)
  let draftTitle = $state('')
  let draftLines = $state<SessionsLineEdit[]>([])
  const locked = $derived(busy || editing !== null)

  const editingNote = (id: number) => editing?.kind === 'note' && editing.id === id
  // las líneas que cambiaron; un texto vacío borra la línea
  const changed = (n: SessionsNote) => (n.lines ?? []).flatMap((l) => {
    const text = draftLines.find((d) => d.id === l.id)?.text.trim() ?? l.text
    return text === l.text ? [] : [{ id: l.id, text }]
  })
  const savable = (n: SessionsNote) => changed(n).length > 0 && draftLines.some((d) => d.text.trim() !== '')

  function editTitle() {
    draftTitle = view.title
    editing = { kind: 'title' }
  }

  function editNote(n: SessionsNote) {
    draftLines = (n.lines ?? []).map((l) => ({ id: l.id, text: l.text }))
    editing = { kind: 'note', id: n.id }
  }

  function cancel() {
    editing = null
  }

  function saveTitle() {
    const title = draftTitle.trim()
    if (!title) return
    editing = null
    if (title === view.title) return
    const topic = view.id
    onsave({ ...view, title }, () => ManagerService.SessionsRenameTopic(topic, title))
  }

  function saveNote(n: SessionsNote) {
    if (!savable(n)) return
    const edits = changed(n)
    editing = null
    onsave(withLines(n, edits), () => ManagerService.SessionsEditNote(n.id, edits))
  }

  // la vista con las líneas de la nota ya corregidas (las borradas, afuera)
  function withLines(n: SessionsNote, edits: SessionsLineEdit[]): SessionsTopicView {
    const lines = (n.lines ?? []).flatMap((l) => {
      const edit = edits.find((e) => e.id === l.id)
      if (!edit) return [l]
      return edit.text ? [{ ...l, text: edit.text }] : []
    })
    return { ...view, notes: (view.notes ?? []).map((note) => (note.id === n.id ? { ...note, lines } : note)) }
  }
</script>

<Modal title={view.title} size="wide" {onclose}>
  {#snippet heading()}
    {#if editing?.kind === 'title'}
      <span class="title edit">
        <InlineEdit bind:value={draftTitle} label={app.t('Título del tema', 'Topic title')} focus onsave={saveTitle} oncancel={cancel} />
        {@render confirm(saveTitle, draftTitle.trim() !== '')}
      </span>
    {:else}
      <span class="title">
        <button type="button" class="plain" disabled={locked} title={app.t('Editar el título', 'Edit the title')} onclick={editTitle}>{view.title}</button>
        <button type="button" class="btn small" disabled={locked} aria-label={app.t('Editar el título', 'Edit the title')} title={app.t('Editar el título', 'Edit the title')} onclick={editTitle}><Icon name="pencil" /></button>
      </span>
    {/if}
  {/snippet}

  {#if view.tags?.length}<p class="meta">{view.tags.join(' · ')}</p>{/if}
  {#each view.notes ?? [] as n (n.id)}
    {@const open = editingNote(n.id)}
    <div class="note">
      <div class="note-head">
        <small>{n.at || app.t('Sin fecha', 'No date')} · {n.agent} · <span class="mono">{n.session}</span></small>
        <span class="tools">
          {#if open}
            {@render confirm(() => saveNote(n), savable(n))}
          {:else}
            <button type="button" class="btn small" disabled={locked} aria-label={app.t('Editar nota', 'Edit note')} title={app.t('Editar nota', 'Edit note')} onclick={() => editNote(n)}><Icon name="pencil" /></button>
            <button type="button" class="btn small danger" disabled={locked} aria-label={app.t('Borrar nota', 'Delete note')} onclick={() => onforget(n.id)}><Icon name="close" /></button>
          {/if}
        </span>
      </div>
      <ul>
        {#each n.lines ?? [] as l (l.id)}
          {@const i = open ? draftLines.findIndex((d) => d.id === l.id) : -1}
          <li>
            {#if i >= 0}
              <InlineEdit bind:value={draftLines[i].text} label={app.t('Línea de la nota', 'Note line')} focus={i === 0} onsave={() => saveNote(n)} oncancel={cancel} />
            {:else}
              {l.text}
              {#if l.unverified}<span class="tag warn">{app.t('Sin verificar', 'Unverified')}</span>{/if}
              {#each l.also ?? [] as o}<small class="also">{app.t('También', 'Also')}: {o.at || app.t('Sin fecha', 'No date')} · {o.agent} · <span class="mono">{o.session}</span></small>{/each}
            {/if}
          </li>
        {/each}
      </ul>
      {#if n.unverified?.length}<p class="meta warn">{app.t('Sin respaldo en la conversación', 'Not backed by the conversation')}: {n.unverified.join(', ')}</p>{/if}
    </div>
  {/each}
  {#snippet actions()}<button type="button" class="btn" onclick={onclose}>{app.t('Cerrar', 'Close')}</button>{/snippet}
</Modal>

<!-- Guardar y Cancelar de una edición, en el lugar del lápiz -->
{#snippet confirm(save: () => void, enabled: boolean)}
  <button type="button" class="btn small" disabled={!enabled} aria-label={app.t('Guardar', 'Save')} title={app.t('Guardar', 'Save')} onclick={save}><Icon name="check" /></button>
  <button type="button" class="btn small" aria-label={app.t('Cancelar', 'Cancel')} title={app.t('Cancelar', 'Cancel')} onclick={cancel}><Icon name="undo" /></button>
{/snippet}

<style>
  .title { display: flex; align-items: center; gap: 8px; min-width: 0 }
  .title.edit { align-items: flex-start }
  .title.edit :global(.inline-edit) { flex: 1 }
  .plain { padding: 0; border: 0; background: none; font: inherit; color: inherit; text-align: left; cursor: text; min-width: 0 }
  .plain:disabled { cursor: default }
  .warn { color: #a15c00 }
  .note { border-top: 1px solid var(--line); padding: 10px 0 }
  .note-head { display: flex; align-items: center; justify-content: space-between; gap: 8px }
  .note-head small { color: var(--muted) }
  .tools { display: flex; gap: 6px; flex: none }
  .note ul { margin: 6px 0 0 18px; padding: 0 }
  .note li { margin: 3px 0 }
  .also { display: block; color: var(--muted) }
</style>
