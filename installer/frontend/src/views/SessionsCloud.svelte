<script lang="ts">
  // Sesiones Cloud: proveedores gratuitos que procesan la memoria de sesiones antes que el modelo
  // local, que queda siempre de última opción. Cada acción se guarda en el momento; la clave, la cuenta y
  // el modelo se cargan en CloudProviderEditor.svelte.
  import { onMount } from 'svelte'
  import { Browser } from '@wailsio/runtime'
  import { app } from '../lib/app.svelte'
  import { attempt } from '../lib/actions'
  import { PauseClock, pauseText } from '../lib/pause.svelte'
  import { moveItem } from '../lib/reorder'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { SessionsCloud, SessionsCloudProvider } from '../../bindings/github.com/quiro90/unicorn/installer'
  import AdvancedLink from '../components/AdvancedLink.svelte'
  import CloudProviderEditor from '../components/CloudProviderEditor.svelte'
  import ConfirmDialog, { type Confirmation } from '../components/ConfirmDialog.svelte'
  import Icon from '../components/Icon.svelte'
  import ReorderList from '../components/ReorderList.svelte'
  import Toggle from '../components/Toggle.svelte'

  let { onsessions }: { onsessions: () => void } = $props()

  let status = $state<SessionsCloud | null>(null)
  let confirm = $state<Confirmation | null>(null)
  const pauses = new PauseClock()

  let editing = $state<string | null>(null) // el proveedor abierto en la ventana de edición

  const providers = $derived(status?.providers ?? [])
  const edited = $derived(providers.find((p) => p.name === editing) ?? null)
  const ready = (p: SessionsCloudProvider) => p.active && !p.missing
  const usable = $derived(providers.some(ready))
  const paused = (p: SessionsCloudProvider) => p.active && pauses.active(p.pauseUntil)

  const refresh = () => attempt(async () => {
    status = await ManagerService.SessionsCloudStatus()
    if (app.state) Object.assign(app.state, { sessionsOn: status.sessionsOn, cloudOn: status.enabled })
  })
  onMount(() => { refresh() })

  async function call(action: () => Promise<unknown>, done?: string) {
    await attempt(action, done)
    await refresh()
  }

  function toggle(on: boolean) {
    if (!on) {
      call(() => ManagerService.SessionsCloudEnable(false), app.t('Sesiones Cloud desactivado', 'Cloud Sessions turned off'))
      return
    }
    confirm = {
      title: app.t('Las conversaciones salen de tu equipo', 'Your conversations leave your machine'),
      text: app.t(
        'Los fragmentos se envían al proveedor activo y quedan sujetos a sus condiciones de privacidad, almacenamiento y entrenamiento. Unicorn oculta las claves que reconoce, pero puede no detectar todo. El modelo local es más privado: no envía nada.',
        'Fragments are sent to the active provider and are subject to its privacy, storage and training terms. Unicorn hides the secrets it recognizes, but it may not catch everything. The local model is more private: it sends nothing.'),
      label: app.t('Entiendo, activar', 'I understand, turn on'),
      danger: false,
      action: () => call(() => ManagerService.SessionsCloudEnable(true), app.t('Sesiones Cloud activado', 'Cloud Sessions turned on')),
    }
  }

  function move(source: SessionsCloudProvider, target: SessionsCloudProvider) {
    if (!status) return
    const names = providers.map((p) => p.name)
    const next = moveItem(providers, names.indexOf(source.name), names.indexOf(target.name))
    // se ve enseguida; si no se pudo guardar, la relectura lo corrige
    status = { ...status, providers: next }
    call(() => ManagerService.SessionsCloudOrder(next.filter((p) => p.active).map((p) => p.name)))
  }

  function tag(p: SessionsCloudProvider): { text: string; kind: string } {
    if (p.active && p.missing === 'key') return { text: app.t('Falta la clave', 'Key needed'), kind: 'warn' }
    if (p.active && p.missing) return { text: app.t('Falta el Account ID', 'Account ID needed'), kind: 'warn' }
    if (paused(p)) return { text: app.t('En pausa', 'Paused'), kind: 'warn' }
    if (p.active) return { text: app.t('Activo', 'On'), kind: '' }
    if (p.missing !== 'key') return { text: app.t('Inactivo, con clave', 'Off, key saved'), kind: 'neutral' }
    return { text: app.t('Opcional', 'Optional'), kind: 'neutral' }
  }
</script>

{#if status && !status.sessionsOn}
  <div class="notice"><Icon name="info" /><span>{app.t('Primero activá la memoria de sesiones.', 'Turn session memory on first.')}
    {#if providers.some((p) => p.missing !== 'key')}{app.t('Tus proveedores, su orden y sus claves se conservan.', 'Your providers, their order and their keys are kept.')}{/if}
    <button type="button" class="link" onclick={onsessions}>{app.t('Ir a Sesiones', 'Go to Sessions')}</button></span></div>
{/if}

{#if status}
  {@const on = status.sessionsOn}
  <div class="glass card" class:off={!on}>
    <div class="head">
      <div>
        <h2>{app.t('Procesar con proveedores cloud', 'Process with cloud providers')}</h2>
        <p>{app.t('Procesa la memoria de sesiones sin cargar tu equipo. Unicorn usa el primer proveedor disponible; si falla, tarda o se queda sin cupo, pasa al siguiente.', 'Processes session memory without loading your machine. Unicorn uses the first available provider; if it fails, is slow or runs out of quota, it moves on to the next.')}</p>
      </div>
      <Toggle on={on && status.enabled} disabled={!on} label={app.t('Sesiones Cloud', 'Cloud Sessions')} onchange={toggle} />
    </div>
    {#if on && status.enabled && !usable}
      <div class="notice"><Icon name="info" />{app.t('Añadí al menos un proveedor. Mientras tanto, procesa el modelo local.', 'Add at least one provider. Until then, the local model does the work.')}</div>
    {/if}
    <p class="meta terms">{app.t('Las API gratuitas dependen de cada proveedor y están sujetas a sus condiciones. Usá una cuenta sin facturación: con una cuenta paga, el proveedor podría cobrarte.', 'Free APIs depend on each provider and are subject to its terms. Use an account without billing: with a paid account, the provider could charge you.')}</p>
  </div>

  <div class="glass card" class:off={!on}>
    <div class="subhead first">
      <h2>{app.t('Proveedores', 'Providers')}</h2>
      <small>{app.t('Los activos se usan en este orden.', 'Active ones are used in this order.')} <AdvancedLink /></small>
    </div>
    <ReorderList rows={providers} movable={(p) => on && p.active} onmove={move}>
      {#snippet row(p)}
        {@const s = tag(p)}
        <div class="body">
          <div class="provider-name"><h3>{p.label}</h3><span class="tag" class:neutral={s.kind === 'neutral'} class:warn={s.kind === 'warn'}>{s.text}</span></div>
          <p class="mono">{p.model}</p>
          <p>{app.lang === 'en' ? p.quotaEn : p.quotaEs} · <button type="button" class="link" onclick={() => Browser.OpenURL(p.limitsUrl)}>{app.t('ver límites', 'see limits')}</button></p>
          {#if paused(p)}<small>{pauseText(p.pauseReason, p.pauseUntil)}</small>{/if}
          {#if p.missing === 'key'}<button type="button" class="mutedlink" onclick={() => Browser.OpenURL(p.keyUrl)}>{app.t('Obtener clave', 'Get a key')}<Icon name="external" /></button>{/if}
        </div>
        {#if p.missing !== 'key' || p.active}
          <Toggle on={p.active} disabled={!on || (!p.active && !!p.missing)} label={p.label} onchange={(active) => call(() => ManagerService.SessionsCloudSetActive(p.name, active))} />
        {/if}
        <button type="button" class="btn small" disabled={!on} onclick={() => (editing = p.name)}>{p.missing === 'key' ? app.t('Añadir', 'Add') : app.t('Editar', 'Edit')}</button>
      {/snippet}
      {#snippet footer()}
        <div class="listrow local-row">
          <span class="tile-icon"><Icon name="brain" /></span>
          <div class="body"><h3>{app.t('Modelo local', 'Local model')}{status?.localModel ? ` · ${status.localModel}` : ''}</h3><p>{app.t('Siempre disponible, última opción. No envía nada.', 'Always available, last option. It sends nothing.')}</p></div>
        </div>
      {/snippet}
    </ReorderList>
  </div>
{/if}

{#if edited}
  <CloudProviderEditor provider={edited} savedAccount={status?.account ?? ''} onchange={refresh} onclose={() => (editing = null)} />
{/if}

<ConfirmDialog bind:request={confirm} />

<style>
  .head { display: flex; align-items: flex-start; justify-content: space-between; gap: 18px }
  .head p { margin-top: 5px }
  .terms { margin-top: 12px; word-break: normal }
  .off h2, .off .terms, .off p { opacity: .6 }
  .card .notice { margin: 14px 0 0 }
  .subhead.first { margin-top: 0 }
  .local-row { border-top: 1px dashed var(--line) }
</style>
