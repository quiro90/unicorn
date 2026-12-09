<script lang="ts">
  // Con Unicorn instalado, solo se usa el Manager de ~/.unicorn/bin. Otro ejecutable (uno recién
  // descargado) solo puede actualizar la instalación: pisa el binario y la copia del Manager,
  // vuelve a aplicar lo elegido, abre el instalado y se cierra.
  import { app } from '../lib/app.svelte'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import Icon from '../components/Icon.svelte'
  import Logo from '../components/Logo.svelte'
  import OperationLog from '../components/OperationLog.svelte'
  import NextSteps from '../components/NextSteps.svelte'
  import Note from '../components/Note.svelte'
  import OpenManagerButton from '../components/OpenManagerButton.svelte'
  import { keepNext } from '../lib/actions'

  const s = $derived(app.state)
  const op = $derived(app.op)

  let installed = $state(false)
  let resetFiles = $state<string[]>([])
  const order = $derived(s?.versionOrder ?? 0)
  const blocked = $derived(order < 0)
  const unknown = $derived(!s?.installedVersion)

  async function update() {
    if (installed || blocked || op?.running) return
    const title = order > 0 ? app.t('Actualizando Unicorn', 'Updating Unicorn') : app.t('Reinstalando Unicorn', 'Reinstalling Unicorn')
    const ok = await app.run(title, async () => {
      const result = await ManagerService.Update()
      resetFiles = result?.reset ?? []
      keepNext(result)
    }, 'home')
    if (ok) {
      installed = true
      // se queda en esta pantalla si hay algo que leer: archivos restablecidos o pasos pendientes
      if (!resetFiles.length && !app.op?.next.length) await app.openInstalled()
    } else {
      // La versión instalada pudo cambiar después de abrir la ventana.
      await app.load(true).catch(() => {})
    }
  }
</script>

<section class="glass intro update">
  <div class="hero-art"><Logo /></div>
  <h1>{installed ? app.t('Unicorn está instalado', 'Unicorn is installed')
    : blocked ? app.t('Ya tenés una versión más reciente instalada', 'A newer version is already installed')
    : op?.error ? app.t('La instalación se interrumpió', 'Installation interrupted')
    : order > 0 ? app.t('Actualizar Unicorn', 'Update Unicorn') : app.t('Reinstalar Unicorn', 'Reinstall Unicorn')}</h1>
  <div class="versions">
    <div><small>{app.t('Instalada', 'Installed')}</small><b class="mono">{s?.installedVersion || '—'}</b></div>
    <Icon name="arrow" />
    <div><small>{app.t('Este Manager', 'This Manager')}</small><b class="mono">{s?.managerVersion}</b></div>
  </div>
  {#if installed}
    {#if resetFiles.length}<p>{app.t('Se restableció la configuración predeterminada de', 'Restored default settings for')} {resetFiles.join(', ')}.</p>{/if}
    {#if op && resetFiles.length}
      <OperationLog><NextSteps steps={op.next} /></OperationLog>
    {:else if op?.next.length}
      <div class="operation"><NextSteps steps={op.next} /></div>
    {/if}
    {#if app.openError}<div class="notice error open-error" role="alert">{app.openError}</div>{/if}
    <OpenManagerButton />
  {:else}
    {#if unknown}
      <Note>{app.t('No se pudo comprobar la versión instalada. Reinstalar la reemplaza por esta.', 'Could not check the installed version. Reinstalling replaces it with this one.')}</Note>
    {/if}
    {#if !blocked}
      <p>{app.t('Se usarán los archivos de este Manager. Si el Manager instalado está abierto, cerralo antes de continuar.', 'This Manager contains the files to install. Close the installed Manager before continuing.')}</p>
    {/if}
    {#if op?.place === 'home'}<OperationLog />{/if}
    {#if !blocked}
      <button type="button" class="btn primary" disabled={op?.running} onclick={update}>
        <Icon name={order > 0 ? 'download' : 'refresh'} />{op?.running ? app.t('Trabajando…', 'Working…') : op?.error ? app.t('Reintentar la instalación', 'Retry installation') : order > 0 ? app.t('Actualizar', 'Update') : app.t('Reinstalar', 'Reinstall')}
      </button>
    {/if}
  {/if}
</section>

<style>
  .versions { display: flex; align-items: center; gap: 18px; margin: 6px 0 16px }
  .versions div { display: grid; gap: 2px }
  .versions small { color: var(--muted) }
  .open-error { align-self: stretch; margin-bottom: 16px }
</style>
