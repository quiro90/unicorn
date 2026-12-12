<script lang="ts">
  // La ventana de un proveedor de Sesiones Cloud: su clave, la cuenta si la pide y el modelo. La
  // clave se escribe en un campo oculto, va al almacén seguro y nunca vuelve a la ventana.
  import { untrack } from 'svelte'
  import { Browser } from '@wailsio/runtime'
  import { app } from '../lib/app.svelte'
  import { attempt } from '../lib/actions'
  import { errorText } from '../lib/errors'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { SessionsCloudCheck, SessionsCloudProvider } from '../../bindings/github.com/quiro90/unicorn/installer'
  import Icon from './Icon.svelte'
  import Modal from './Modal.svelte'

  let { provider: p, savedAccount, onchange, onclose }: {
    provider: SessionsCloudProvider
    savedAccount: string
    // algo se guardó o se borró: hay que releer el estado
    onchange: () => Promise<unknown>
    onclose: () => void
  } = $props()

  // lo escrito, que todavía no se guardó: parte de lo guardado y no lo sigue
  let key = $state('')
  let account = $state(untrack(() => savedAccount))
  let alternative = $state(untrack(() => !!p.alternative && p.model === p.alternative))
  let error = $state('')
  let check = $state<SessionsCloudCheck | null>(null)
  let working = $state<'save' | 'test' | null>(null)

  const note = $derived(app.lang === 'en' ? p.noteEn : p.noteEs)

  // save guarda lo escrito; devuelve si quedó bien
  async function save(): Promise<boolean> {
    error = ''
    if (!key.trim() && p.missing === 'key') {
      error = app.t('Ingresá la clave.', 'Enter the key.')
      return false
    }
    if (p.needsAccount && !/^[0-9a-f]{32}$/i.test(account.trim())) {
      error = app.t('El Account ID son 32 letras y números, sin guiones.', 'The Account ID is 32 letters and numbers, no dashes.')
      return false
    }
    try {
      await ManagerService.SessionsCloudSave({ name: p.name, key: key.trim(), account: account.trim(), alternative })
      key = ''
      await onchange()
      return true
    } catch (err) {
      error = errorText(err)
      return false
    }
  }

  async function saveAndClose() {
    working = 'save'
    if (await save()) {
      onclose()
      app.say(app.t('Guardado', 'Saved'))
    }
    working = null
  }

  // probar usa la clave guardada: primero guarda lo escrito
  async function test() {
    working = 'test'
    check = null
    if (await save()) {
      try {
        check = await ManagerService.SessionsCloudTest(p.name)
      } catch (err) {
        error = errorText(err)
      }
      await onchange()
    }
    working = null
  }

  function checkText(c: SessionsCloudCheck): string {
    if (c.ok) return app.t(`Funciona (${(c.ms / 1000).toFixed(1)} s)`, `It works (${(c.ms / 1000).toFixed(1)} s)`)
    const reasons: Record<string, [string, string]> = {
      timeout: ['No respondió a tiempo. Probá de nuevo o subí el límite en Avanzado.', 'It did not answer in time. Try again or raise the limit in Advanced.'],
      busy: ['La clave sirve, pero el proveedor está saturado o llegaste al límite por minuto.', 'The key works, but the provider is busy or you hit the per-minute limit.'],
      quota: ['La clave sirve, pero no queda cupo.', 'The key works, but there is no quota left.'],
      invalid_key: ['Clave rechazada: revisá que esté completa y tenga permisos.', 'Key rejected: check that it is complete and has permissions.'],
    }
    return app.t(...(reasons[c.failure] ?? ['El proveedor no pudo responder.', 'The provider could not answer.']))
  }

  async function removeKey() {
    working = 'save'
    const removed = await attempt(() => ManagerService.SessionsCloudRemoveKey(p.name), app.t(`Clave de ${p.label} borrada`, `${p.label} key deleted`))
    await onchange()
    working = null
    if (removed) onclose()
  }
</script>

<Modal title={p.label} {onclose}>
  <p>{app.lang === 'en' ? p.helpEn : p.helpEs}
    <button type="button" class="mutedlink" onclick={() => Browser.OpenURL(p.keyUrl)}>{app.t('Obtener clave', 'Get a key')}<Icon name="external" /></button></p>
  {#if note}<div class="notice warn" role="note"><Icon name="info" />{note}</div>{/if}
  <form onsubmit={(e) => { e.preventDefault(); saveAndClose() }}>
    <div class="field">
      <label for="cloud-key">{app.t('Clave de API', 'API key')}</label>
      <input id="cloud-key" type="password" autocomplete="off" spellcheck="false" bind:value={key}
        placeholder={p.missing === 'key' ? '' : app.t('Vacío conserva la clave guardada', 'Leave empty to keep the saved key')} />
    </div>
    <small>{app.t('Se guarda en el almacén seguro. Es independiente de las claves de Servicios API.', 'It is saved to the secure store. It is independent from the keys in API services.')}</small>
    {#if p.needsAccount}
      <div class="field">
        <label for="cloud-account">Account ID</label>
        <input id="cloud-account" autocomplete="off" spellcheck="false" bind:value={account} />
      </div>
    {/if}
    {#if p.alternative}
      <div class="field">
        <label for="cloud-model">{app.t('Modelo', 'Model')}</label>
        <select id="cloud-model" bind:value={alternative}>
          <option value={false}>{app.t('Recomendado', 'Recommended')} ({p.recommended})</option>
          <option value={true}>{p.alternative}</option>
        </select>
      </div>
    {:else}
      <div class="field"><span class="label">{app.t('Modelo', 'Model')}</span><p class="mono">{p.recommended}</p></div>
    {/if}
    {#if error}<div class="notice error" role="alert">{error}</div>{/if}
    {#if check}<div class="notice" class:error={!check.ok} role="status">{checkText(check)}</div>{/if}
    <div class="foot">
      {#if p.missing !== 'key'}
        <button type="button" class="btn danger small" disabled={working !== null} onclick={removeKey}><Icon name="trash" />{app.t('Quitar clave', 'Remove key')}</button>
      {:else}<span></span>{/if}
      <div class="top-actions">
        <button type="button" class="btn" disabled={working !== null} onclick={test}>{working === 'test' ? app.t('Probando…', 'Testing…') : app.t('Probar conexión', 'Test connection')}</button>
        <button type="submit" class="btn primary" disabled={working !== null}><Icon name="check" />{app.t('Guardar', 'Save')}</button>
      </div>
    </div>
  </form>
</Modal>

<style>
  .field .label { font-weight: 650; font-size: 12px }
  .notice.warn { background: #fbf0dc; border-color: #f1dcae; color: #7a5810; margin: 12px 0 0 }
  :global(.dark) .notice.warn { background: #4a3c1c; border-color: #6d5a2c; color: #f1d08b }
</style>
