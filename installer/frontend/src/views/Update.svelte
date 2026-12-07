<script lang="ts">
  // Con Unicorn instalado, solo se usa el Manager de ~/.unicorn/bin. Otro ejecutable (uno recién
  // descargado) solo puede actualizar la instalación: pisa el binario y la copia del Manager,
  // vuelve a aplicar lo elegido, abre el instalado y se cierra.
  import { app } from '../lib/app.svelte'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import Icon from '../components/Icon.svelte'
  import Logo from '../components/Logo.svelte'
  import OperationLog from '../components/OperationLog.svelte'

  const s = $derived(app.state)
  const op = $derived(app.op)

  async function update() {
    const title = s?.upgrade ? app.t('Actualizando Unicorn', 'Updating Unicorn') : app.t('Reinstalando Unicorn', 'Reinstalling Unicorn')
    if (await app.run(title, () => ManagerService.Update(), 'home')) app.closeNow()
  }
</script>

<section class="glass intro update">
  <div class="hero-art"><Logo /></div>
  <h1>{s?.upgrade ? app.t('Hay una versión nueva para instalar', 'There is a new version to install') : app.t('Unicorn ya está instalado', 'Unicorn is already installed')}</h1>
  <p>{app.t('Este Manager no es el instalado. El que se usa es el de', 'This Manager is not the installed one. The one in use is')} <span class="mono">{s?.bin}</span>.</p>
  <div class="versions">
    <div><small>{app.t('Instalada', 'Installed')}</small><b class="mono">{s?.installedVersion || '—'}</b></div>
    <Icon name="arrow" />
    <div><small>{app.t('Este Manager', 'This Manager')}</small><b class="mono">{s?.managerVersion}</b></div>
  </div>
  {#if !s?.upgrade}
    <div class="notice"><Icon name="info" /><span>{app.t('Es la misma versión o una anterior: reinstalar la reemplaza por esta.', 'It is the same version or an older one: reinstalling replaces it with this one.')}</span></div>
  {/if}
  <p class="small">{app.t('Se reemplazan unicorn y el Manager instalados, se vuelve a aplicar lo que ya elegiste (agentes, hooks, servicios) y se abre el Manager instalado. Si está abierto, cerralo antes.', 'The installed unicorn and Manager are replaced, what you already chose (agents, hooks, services) is applied again and the installed Manager opens. If it is open, close it first.')}</p>
  {#if op?.place === 'home'}
    <div class="log"><OperationLog /></div>
  {/if}
  <button type="button" class="btn primary" disabled={op?.running} onclick={update}>
    <Icon name={s?.upgrade ? 'download' : 'refresh'} />{op?.running ? app.t('Trabajando…', 'Working…') : s?.upgrade ? app.t('Actualizar', 'Update') : app.t('Reinstalar', 'Reinstall')}
  </button>
</section>

<style>
  .versions { display: flex; align-items: center; gap: 18px; margin: 6px 0 16px }
  .versions div { display: grid; gap: 2px }
  .versions small { color: var(--muted) }
  .small { font-size: 12px; color: var(--muted) }
  .log { max-height: 240px; overflow: auto; margin: 0 0 14px; text-align: left }
</style>
