<script lang="ts">
  // Búsqueda integrada, API inteligentes y motores de pago. La clave se escribe en un campo
  // oculto, queda solo en memoria hasta aplicar y nunca se muestra: de lo guardado solo se sabe
  // si está configurado.
  import { Browser } from '@wailsio/runtime'
  import { app, monogram } from '../lib/app.svelte'
  import type { ProviderState } from '../../bindings/github.com/quiro90/unicorn/installer'
  import Modal from './Modal.svelte'
  import Icon from './Icon.svelte'

  let editing = $state<ProviderState | null>(null)
  let key = $state('')
  let error = $state('')

  const providers = $derived(app.state?.providers ?? [])
  const initials = (label: string) => monogram(label)

  // sibling es otro proveedor de la misma cuenta con clave (guardada o nueva) para reutilizar.
  function sibling(p: ProviderState): ProviderState | undefined {
    return providers.find((q) => q.name !== p.name && p.account && q.account === p.account &&
      (q.configured || app.draft.keys.has(q.name)))
  }

  function status(p: ProviderState): { text: string; neutral: boolean } {
    const selected = app.draft.providers.has(p.name)
    if (selected && app.draft.keys.has(p.name)) return { text: app.t('Clave nueva', 'New key'), neutral: false }
    if (selected && p.configured) return { text: app.t('Configurada', 'Configured'), neutral: false }
    if (selected) return { text: app.t(`Reutiliza ${sibling(p)?.label ?? ''}`, `Reuses ${sibling(p)?.label ?? ''}`), neutral: false }
    if (p.configured) return { text: app.t('Se quitará al aplicar', 'Removed on apply'), neutral: true }
    return { text: app.t('Opcional', 'Optional'), neutral: true }
  }

  function open(p: ProviderState) {
    editing = p
    key = ''
    error = ''
  }

  function save() {
    const p = editing
    if (!p) return
    const value = key.trim()
    if (value) app.draft.keys.set(p.name, value)
    else if (!p.configured && !sibling(p)) {
      error = app.t('Escribí la clave: sin ella el proveedor no funciona.', 'Type the key: the provider does not work without it.')
      return
    }
    app.draft.providers.add(p.name)
    editing = null
  }

  function remove() {
    if (!editing) return
    app.draft.providers.delete(editing.name)
    app.draft.keys.delete(editing.name)
    editing = null
  }
</script>

{#snippet rows(stage: string)}
  <div class="list">
    {#each providers.filter((p) => p.stage === stage) as p (p.name)}
      {@const s = status(p)}
      <div class="listrow">
        <span class="tile-icon">{initials(p.label)}</span>
        <div class="body">
          <div class="provider-name"><h3>{p.label}</h3><span class="tag" class:neutral={s.neutral}>{s.text}</span></div>
          <button type="button" class="mutedlink" onclick={() => Browser.OpenURL(p.url)}>{app.t('Obtener clave', 'Get a key')}<Icon name="external" /></button>
        </div>
        <button type="button" class="btn small" onclick={() => open(p)}>
          {app.draft.providers.has(p.name) ? app.t('Editar', 'Edit') : app.t('Añadir', 'Add')}
        </button>
      </div>
    {/each}
  </div>
{/snippet}

<div class="glass card">
  <div class="section-title" style="margin-top:0">
    <div><h2>{app.t('Búsqueda integrada', 'Built-in search')}</h2><p>{app.t('No requiere clave: siempre activa.', 'No key needed: always on.')}</p></div>
    <span class="tag">{app.t('Siempre disponible', 'Always available')}</span>
  </div>
  <div class="provider-name">{#each app.state?.freeEngines ?? [] as e}<span class="tag neutral">{e}</span>{/each}</div>
</div>
<div class="grid two" style="margin-top:14px">
  <div class="glass card providers">
    <h2>{app.t('Respuestas inteligentes', 'Smart answers')}</h2>
    <p>{app.t('Responden con fuentes; se prueba una por vez, en este orden.', 'They answer with sources; one is tried at a time, in this order.')}</p>
    {@render rows('answer')}
  </div>
  <div class="glass card providers">
    <h2>{app.t('Motores de búsqueda', 'Search engines')}</h2>
    <p>{app.t('De pago; se suman al buscador integrado, uno por vez.', 'Paid; added to the built-in search, one at a time.')}</p>
    {@render rows('search')}
  </div>
</div>

{#if editing}
  {@const p = editing}
  {@const reuse = sibling(p)}
  <Modal title={p.label} onclose={() => (editing = null)}>
    <p>{app.lang === 'en' ? p.helpEn : p.helpEs}</p>
    <form onsubmit={(e) => { e.preventDefault(); save() }}>
      <div class="field">
        <label for="key">{app.t('Clave de API', 'API key')}</label>
        <input id="key" type="password" autocomplete="off" spellcheck="false" bind:value={key}
          placeholder={p.configured ? app.t('Vacío conserva la guardada', 'Empty keeps the saved one') : reuse ? app.t(`Vacío reutiliza la de ${reuse.label}`, `Empty reuses the ${reuse.label} one`) : ''} />
      </div>
      <small>{app.t('Se guarda solo en el almacén seguro del sistema; nunca se vuelve a mostrar.', 'Saved only in the system secure store; never shown again.')}</small>
      {#if error}<div class="notice error" style="margin:12px 0 0">{error}</div>{/if}
      <div class="foot">
        {#if app.draft.providers.has(p.name)}
          <button type="button" class="btn danger small" onclick={remove}><Icon name="trash" />{app.t('Quitar', 'Remove')}</button>
        {:else}<span></span>{/if}
        <div class="top-actions">
          <button type="button" class="btn" onclick={() => (editing = null)}>{app.t('Cancelar', 'Cancel')}</button>
          <button type="submit" class="btn primary"><Icon name="check" />{app.t('Guardar', 'Save')}</button>
        </div>
      </div>
    </form>
  </Modal>
{/if}
