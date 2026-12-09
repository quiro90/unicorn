<script lang="ts">
  // Búsqueda integrada, API inteligentes y motores de pago. La clave se escribe en un campo
  // oculto, queda solo en memoria hasta aplicar y nunca se muestra: de lo guardado solo se sabe
  // si está configurado. El modelo y la URL (apis.toml) se eligen en la misma ventana: lo
  // recomendado, la alternativa que ofrece unicorn o uno personalizado.
  import { Browser } from '@wailsio/runtime'
  import { app, monogram, type Choice } from '../lib/app.svelte'
  import { errorText } from '../lib/errors'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { ProviderState } from '../../bindings/github.com/quiro90/unicorn/installer'
  import Modal from './Modal.svelte'
  import Icon from './Icon.svelte'

  type Option = 'recommended' | 'alternative' | 'custom'

  let editing = $state<ProviderState | null>(null)
  let key = $state('')
  let reuseKey = $state(false)
  let error = $state('')
  let option = $state<Option>('recommended')
  let customModel = $state('')
  let customUrl = $state('')
  let confirmResetAll = $state(false)

  const providers = $derived(app.state?.providers ?? [])
  const initials = (label: string) => monogram(label)
  // los modelos los informa unicorn: antes de instalar no hay nada que elegir, solo la clave
  const catalog = $derived(providers.some((p) => p.recommended !== ''))
  const selectable = $derived(catalog && !app.state?.apisError)

  // connection: sin modelos que elegir (motores de pago y Brave Answers), solo la URL
  const connection = (p: ProviderState) => p.stage === 'search' || p.name === 'brave-answers'

  function optionOf(p: ProviderState, c: Choice): Option {
    if (!c.model && !c.url) return 'recommended'
    if (p.alternative && c.model === p.alternative && !c.url) return 'alternative'
    return 'custom'
  }

  // sibling es otro proveedor de la misma cuenta con clave (guardada o nueva) para reutilizar.
  function sibling(p: ProviderState): ProviderState | undefined {
    return providers.find((q) => q.name !== p.name && p.account && q.account === p.account &&
      (q.configured || app.draft.keys.has(q.name)))
  }

  function status(p: ProviderState): { text: string; neutral: boolean; warn?: boolean } {
    if (p.problem) return { text: app.t('Revisar', 'Check'), neutral: false, warn: true }
    const selected = app.draft.providers.has(p.name)
    if (selected && app.draft.keys.has(p.name)) return { text: app.t('Clave nueva', 'New key'), neutral: false }
    if (selected && p.configured) return { text: app.t('Configurada', 'Configured'), neutral: false }
    if (selected && !sibling(p)) return { text: app.t('Falta la clave', 'Key needed'), neutral: false, warn: true }
    if (selected) return { text: app.t(`Reutiliza ${sibling(p)?.label ?? ''}`, `Reuses ${sibling(p)?.label ?? ''}`), neutral: false }
    if (p.configured) return { text: app.t('Se quitará al aplicar', 'Removed on apply'), neutral: true }
    return { text: app.t('Opcional', 'Optional'), neutral: true }
  }

  function open(p: ProviderState) {
    editing = p
    key = ''
    error = ''
    reuseKey = app.draft.reuse.has(p.name)
    const c = app.draft.choices.get(p.name) ?? { model: '', url: '' }
    option = optionOf(p, c)
    customModel = option === 'custom' ? c.model : ''
    customUrl = option === 'custom' ? c.url : ''
  }

  function closeEditor() {
    key = ''
    editing = null
  }

  // chosen es la elección de la ventana; null si Personalizado quedó vacío.
  function chosen(p: ProviderState): Choice | null {
    if (option === 'recommended') return { model: '', url: '' }
    if (option === 'alternative') return { model: p.alternative, url: '' }
    const c = { model: connection(p) ? '' : customModel.trim(), url: customUrl.trim() }
    return c.model || c.url ? c : null
  }

  function save() {
    const p = editing
    if (!p) return
    const choice = chosen(p)
    if (!choice) {
      error = connection(p) ? app.t('Escribí la URL.', 'Type the URL.') : app.t('Escribí un modelo o una URL.', 'Type a model or a URL.')
      return
    }
    const value = key.trim()
    const previous = app.draft.choices.get(p.name)
    const changed = choice.model !== (previous?.model ?? '') || choice.url !== (previous?.url ?? '')
    const source = reuseKey ? sibling(p) : undefined
    const hasKey = p.configured || app.draft.keys.has(p.name)
    if (!value && !source && !(hasKey && changed)) {
      error = app.t('Ingresá una clave o cancelá.', 'Enter a key or cancel.')
      return
    }
    if (value) {
      app.draft.keys.set(p.name, value)
      app.draft.reuse.delete(p.name)
    } else if (source) {
      app.draft.reuse.set(p.name, source.name)
    }
    app.draft.providers.add(p.name)
    app.draft.choices.set(p.name, choice)
    closeEditor()
  }

  // resetApis vuelve a lo recomendado en apis.toml (sin nombres, el archivo entero) en el acto.
  async function resetApis(names: string[]) {
    try {
      await ManagerService.ResetApis(names)
      for (const name of names.length ? names : providers.map((p) => p.name)) app.draft.choices.set(name, { model: '', url: '' })
      await app.load(true)
      option = 'recommended'
      customModel = customUrl = ''
      confirmResetAll = false
      if (editing) editing = providers.find((p) => p.name === editing?.name) ?? null
      app.say(app.t('Restablecido', 'Reset'))
    } catch (err) {
      app.say(errorText(err), true)
    }
  }

  function remove() {
    if (!editing) return
    app.draft.providers.delete(editing.name)
    app.draft.keys.delete(editing.name)
    app.draft.reuse.delete(editing.name)
    closeEditor()
  }
</script>

{#snippet rows(stage: string)}
  <div class="list">
    {#each providers.filter((p) => p.stage === stage) as p (p.name)}
      {@const s = status(p)}
      <div class="listrow">
        <span class="tile-icon">{initials(p.label)}</span>
        <div class="body">
          <div class="provider-name"><h3>{p.label}</h3><span class="tag" class:neutral={s.neutral} class:warn={s.warn}>{s.text}</span></div>
          <button type="button" class="mutedlink" onclick={() => Browser.OpenURL(p.keyUrl)}>{app.t('Obtener clave', 'Get a key')}<Icon name="external" /></button>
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
{#if app.state?.apisError}
  <div class="notice error" style="margin:14px 0 0">
    <Icon name="info" />
    <span>{app.t('No se puede leer apis.toml: las respuestas inteligentes y los motores de pago están apagados.', 'apis.toml cannot be read: smart answers and paid engines are off.')} {app.state.apisError}</span>
    <button type="button" class="btn small danger" onclick={() => (confirmResetAll = true)}><Icon name="refresh" />{app.t('Restablecer', 'Reset')}</button>
  </div>
{/if}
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
  <Modal title={p.label} onclose={closeEditor}>
    <p>{app.lang === 'en' ? p.helpEn : p.helpEs}</p>
    <form onsubmit={(e) => { e.preventDefault(); save() }}>
      <div class="field">
        <label for="key">{app.t('Clave de API', 'API key')}</label>
        <input id="key" type="password" autocomplete="off" spellcheck="false" bind:value={key}
          aria-describedby={error ? 'provider-error' : undefined}
          placeholder={p.configured || app.draft.keys.has(p.name) ? app.t('Vacío conserva la clave al editar preferencias', 'Leave empty to keep the key when editing preferences') : ''} />
        {#if reuse && !p.configured && !app.draft.keys.has(p.name) && !key.trim()}
          <label class="check"><input type="checkbox" bind:checked={reuseKey} />{app.t(`Reutilizar la clave de ${reuse.label}`, `Reuse the key from ${reuse.label}`)}</label>
        {/if}
        {#if error}<div id="provider-error" class="notice error" role="alert">{error}</div>{/if}
      </div>
      <small>{app.setup ? app.t('La clave se guarda en el almacén seguro al pulsar Instalar.', 'The key is saved to the secure store when you select Install.')
        : app.t('La clave se guarda en el almacén seguro al pulsar Aplicar cambios.', 'The key is saved to the secure store when you select Apply changes.')}</small>
      {#if selectable}
        <div class="field" style="margin-top:12px">
          <label for="choice">{connection(p) ? app.t('Conexión', 'Connection') : app.t('Modelo', 'Model')}</label>
          <select id="choice" bind:value={option}>
            <option value="recommended">{connection(p) ? app.t('Oficial', 'Official') : app.t(`Recomendado (${p.recommended})`, `Recommended (${p.recommended})`)}</option>
            {#if p.alternative && !connection(p)}<option value="alternative">{p.alternative}</option>{/if}
            <option value="custom">{connection(p) ? app.t('Personalizada', 'Custom') : app.t('Personalizado', 'Custom')}</option>
          </select>
        </div>
        {#if option === 'custom'}
          {#if !connection(p)}
            <div class="field">
              <label for="model">{app.t('Modelo', 'Model')}</label>
              <input id="model" autocomplete="off" spellcheck="false" bind:value={customModel} placeholder={p.recommended} />
            </div>
          {/if}
          <div class="field">
            <label for="url">{connection(p) ? 'URL' : app.t('URL (opcional)', 'URL (optional)')}</label>
            <input id="url" autocomplete="off" spellcheck="false" bind:value={customUrl} placeholder="https://…" />
          </div>
          <small>{app.t('La clave de esta API se envía a esta URL.', 'This API key is sent to this URL.')}</small>
        {/if}
        {#if p.problem}<div class="notice error" style="margin:12px 0 0">{app.t('Esta configuración no se reconoce y la API está apagada:', 'This setting is not recognized and the API is off:')} {p.problem}</div>{/if}
      {/if}
      <div class="foot">
        <div class="top-actions">
          {#if app.draft.providers.has(p.name)}
            <button type="button" class="btn danger small" onclick={remove}><Icon name="trash" />{app.t('Quitar', 'Remove')}</button>
          {/if}
          {#if selectable}
            <button type="button" class="btn small" onclick={() => resetApis([p.name])}><Icon name="refresh" />{app.t('Restablecer', 'Reset')}</button>
          {/if}
        </div>
        <div class="top-actions">
          <button type="button" class="btn" onclick={closeEditor}>{app.t('Cancelar', 'Cancel')}</button>
          <button type="submit" class="btn primary"><Icon name="check" />{app.t('Guardar', 'Save')}</button>
        </div>
      </div>
    </form>
  </Modal>
{/if}

{#if confirmResetAll}
  <Modal title={app.t('¿Restablecer apis.toml?', 'Reset apis.toml?')} onclose={() => (confirmResetAll = false)}>
    <p>{app.t('Se borran los modelos y URL personalizados de todas las API; vuelven los recomendados. Las claves no se tocan.', 'The custom models and URLs of every API are deleted; the recommended ones come back. Keys are kept.')}</p>
    {#snippet actions()}
      <button type="button" class="btn" onclick={() => (confirmResetAll = false)}>{app.t('Cancelar', 'Cancel')}</button>
      <button type="button" class="btn danger" onclick={() => resetApis([])}><Icon name="refresh" />{app.t('Restablecer', 'Reset')}</button>
    {/snippet}
  </Modal>
{/if}
