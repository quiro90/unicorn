<script lang="ts">
  // Flags de llama-server de la memoria de sesiones (Avanzado › Memoria). Los calibrados son los de
  // por defecto: se pueden cambiar, volver a ellos o calibrar de nuevo. Tienen su propio Guardar
  // porque viven en `[sessions] args`, fuera del catálogo de `unicorn settings`.
  import { app } from '../lib/app.svelte'
  import { errorText } from '../lib/errors'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { SessionsStatus } from '../../bindings/github.com/quiro90/unicorn/installer'
  import Icon from '../components/Icon.svelte'
  import Modal from '../components/Modal.svelte'
  import OperationInline from '../components/OperationInline.svelte'

  let status = $state<SessionsStatus | null>(null)
  let argsText = $state('')
  let confirmCalibrate = $state(false)

  const running = $derived(status?.running != null)
  const saved = $derived((status?.args ?? []).join(' '))

  refresh()

  async function refresh() {
    try {
      status = await ManagerService.SessionsStatus()
      argsText = saved
    } catch (err) {
      app.say(errorText(err), true)
    }
  }

  async function call(action: () => Promise<unknown>, done: string) {
    try {
      await action()
      app.say(done)
    } catch (err) {
      app.say(errorText(err), true)
    }
    await refresh()
  }

  async function recalibrate() {
    confirmCalibrate = false
    await app.run(app.t('Calibrando llama-server', 'Calibrating llama-server'), () => ManagerService.SessionsRecalibrate(), 'advanced')
    await refresh()
  }
</script>

<section class="glass card">
  <h2><Icon name="terminal" />llama-server</h2>
  <p>{app.t('Flags con los que la memoria de sesiones lanza llama-server. Los calibrados son los de por defecto; podés cambiarlos y volver a ellos. Se guardan en [sessions] args de unicorn.toml; el llama-server se cambia en Instalados.', 'Flags session memory launches llama-server with. The calibrated ones are the default; you can change them and go back to them. They are saved in [sessions] args of unicorn.toml; the llama-server is changed in Installed.')}</p>
  <label for="args"><h3>{app.t('Flags', 'Flags')}</h3></label>
  <div class="row">
    <input id="args" class="mono grow" bind:value={argsText} />
    <button type="button" class="btn small" disabled={argsText === saved} onclick={() => call(() => ManagerService.SessionsSetArgs(argsText), app.t('Guardado', 'Saved'))}>{app.t('Guardar', 'Save')}</button>
  </div>
  <p class="mono small">{app.t('Calibrado', 'Calibrated')}: {(status?.calibrated ?? []).join(' ') || '—'}</p>
  {#each status?.trials ?? [] as t}
    <p class="small"><span class="mono">{(t.args ?? []).join(' ')}</span> · {t.ok ? `${app.t('lee', 'reads')} ${Math.round(t.read ?? 0)} t/s · ${app.t('escribe', 'writes')} ${(t.write ?? 0).toFixed(1)} t/s` : t.error}</p>
  {/each}
  <div class="foot">
    <button type="button" class="btn" disabled={!status?.calibrated?.length} onclick={() => call(() => ManagerService.SessionsResetArgs(), app.t('Flags calibrados', 'Calibrated flags'))}>{app.t('Volver a lo calibrado', 'Back to calibrated')}</button>
    <button type="button" class="btn" disabled={running || !!app.op?.running} onclick={() => (confirmCalibrate = true)}><Icon name="refresh" />{app.t('Calibrar de nuevo', 'Calibrate again')}</button>
  </div>
  <OperationInline place="advanced" />
</section>

{#if confirmCalibrate}
  <Modal title={app.t('¿Calibrar de nuevo?', 'Calibrate again?')} onclose={() => (confirmCalibrate = false)}>
    <p>{app.t('Se prueban de nuevo las configuraciones de llama-server y se usan los flags elegidos (reemplazan los personalizados).', 'The llama-server settings are tried again and the chosen flags are used (they replace custom ones).')}</p>
    {#snippet actions()}
      <button type="button" class="btn" onclick={() => (confirmCalibrate = false)}>{app.t('Cancelar', 'Cancel')}</button>
      <button type="button" class="btn primary" onclick={recalibrate}>{app.t('Calibrar', 'Calibrate')}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  h2 { display: flex; align-items: center; gap: 8px }
  h2 :global(svg) { width: 18px; height: 18px }
  .row { display: flex; gap: 8px; align-items: center; margin-bottom: 8px }
  .grow { flex: 1; min-width: 0; padding: 8px 10px; border-radius: 10px; border: 1px solid var(--line); background: transparent; color: inherit }
  .small { font-size: 11px; word-break: break-all }
</style>
