<script lang="ts">
  import { app, fmt, type Lang } from '../lib/app.svelte'
  import { errorText } from '../lib/errors'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { Diagnostics, UninstallPreview } from '../../bindings/github.com/quiro90/unicorn/installer'
  import { reapply } from '../lib/actions'
  import Heading from './Heading.svelte'
  import Icon from '../components/Icon.svelte'
  import Modal from '../components/Modal.svelte'

  let diag = $state<Diagnostics | null>(null)
  let confirmUninstall = $state(false)
  let preview = $state<UninstallPreview | null>(null)
  let previewError = $state('')
  const s = $derived(app.state)

  // nombres de los grupos de datos de UninstallPreview (uninstall.go dataGroup)
  const groups: Record<string, [string, string]> = {
    sessions: ['Notas de la memoria de sesiones', 'Session memory notes'],
    relations: ['Memoria de archivos (relaciones aprendidas)', 'File memory (learned relations)'],
    blink: ['Modelos Blink', 'Blink models'],
    gemma: ['Modelo Gemma de la memoria de sesiones', 'Gemma model for session memory'],
    llama: ['llama-server descargados por Unicorn', 'llama-server builds downloaded by Unicorn'],
    other: ['Binarios, configuración, estadísticas y cachés', 'Binaries, settings, statistics and caches'],
  }

  async function askUninstall() {
    confirmUninstall = true
    preview = null
    previewError = ''
    try {
      preview = await ManagerService.UninstallPreview()
    } catch (err) {
      previewError = errorText(err)
    }
  }

  async function showDiagnostics() {
    diag = await ManagerService.Diagnostics()
  }

  async function uninstall() {
    confirmUninstall = false
    if (await app.run(app.t('Desinstalando Unicorn', 'Uninstalling Unicorn'), () => ManagerService.Uninstall())) {
      app.uninstalled = true
    }
  }
</script>

<Heading eyebrow={app.t('Entorno local', 'Local environment')} title={app.t('Configuración', 'Settings')}
  text={app.t('Rutas, idioma, accesos y mantenimiento de la instalación.', 'Paths, language, access and maintenance of the installation.')} />

<div class="grid two">
  <div class="glass card">
    <h2>{app.t('Instalación', 'Installation')}</h2>
    <div class="list">
      <div class="listrow"><span class="tile-icon"><Icon name="folder" /></span><div class="body"><h3>{app.t('Datos', 'Data')}</h3><p class="mono">{s?.home}</p></div></div>
      <div class="listrow"><span class="tile-icon"><Icon name="settings" /></span><div class="body"><h3>{app.t('Configuración', 'Configuration')}</h3><p class="mono">{s?.config}</p></div></div>
      <div class="listrow"><span class="tile-icon"><Icon name="terminal" /></span><div class="body"><h3>{app.t('Binarios', 'Binaries')}</h3><p class="mono">{s?.bin}</p><p>{app.t('CLI y este Manager', 'CLI and this Manager')}</p></div></div>
      <div class="listrow">
        <span class="tile-icon"><Icon name="globe" /></span>
        <div class="body"><label for="lang"><h3>{app.t('Idioma de Unicorn', 'Unicorn language')}</h3></label><p>{app.t('Para este Manager y unicorn stats; la IA siempre lee inglés.', 'For this Manager and unicorn stats; the AI always reads English.')}</p></div>
        <select id="lang" class="inline" value={app.lang} onchange={(e) => app.setLang(e.currentTarget.value as Lang)}>
          <option value="es">Español</option><option value="en">English</option>
        </select>
      </div>
    </div>
  </div>

  <div class="glass card">
    <h2>{app.t('Mantenimiento', 'Maintenance')}</h2>
    <div class="list">
      <button type="button" class="listrow button" onclick={reapply}>
        <span class="tile-icon"><Icon name="refresh" /></span>
        <div class="body"><h3>{app.t('Reaplicar instalación', 'Reapply installation')}</h3><p>{app.t('Reparación completa con la configuración actual: detiene el motor, vuelve a copiar los binarios, el PATH, el acceso directo, la skill y los hooks, y verifica los modelos.', 'Full repair with the current configuration: stops the engine, copies the binaries, PATH, shortcut, skill and hooks again, and verifies the models.')}</p></div><Icon name="chevron" />
      </button>
      <button type="button" class="listrow button" onclick={showDiagnostics}>
        <span class="tile-icon"><Icon name="terminal" /></span>
        <div class="body"><h3>{app.t('Diagnóstico', 'Diagnostics')}</h3><p>{app.t('Versión del CLI, rutas y modelos; solo lectura.', 'CLI version, paths and models; read only.')}</p></div><Icon name="chevron" />
      </button>
    </div>
    <div class="section-title"><h2 class="danger-title">{app.t('Desinstalar Unicorn', 'Uninstall Unicorn')}</h2></div>
    <p>{app.t('Quita skills, hooks, claves, PATH, acceso directo, la tarea programada y la carpeta de Unicorn con sus memorias y modelos. Antes de confirmar se ve el detalle.', 'Removes skills, hooks, keys, PATH, shortcut, the scheduled task and the Unicorn folder with its memories and models. The details are shown before confirming.')}</p>
    <div class="foot"><button type="button" class="btn danger" onclick={askUninstall}><Icon name="trash" />{app.t('Desinstalar', 'Uninstall')}</button></div>
  </div>
</div>

{#if confirmUninstall}
  <Modal title={app.t('¿Desinstalar Unicorn?', 'Uninstall Unicorn?')} size="wide" onclose={() => (confirmUninstall = false)}>
    {#if previewError}
      <div class="notice error" role="alert">{previewError}</div>
    {:else if !preview}
      <p>{app.t('Revisando qué hay instalado…', 'Checking what is installed…')}</p>
    {:else}
      {@const p = preview}
      <p>{app.t('Se borra lo siguiente. No se puede deshacer.', 'The following is removed. It cannot be undone.')}</p>
      <div class="list">
        {#if p.data?.length}
          <div class="listrow"><span class="tile-icon"><Icon name="folder" /></span><div class="body">
            <h3>{app.t('Datos en', 'Data in')} <span class="mono">{p.home}</span></h3>
            {#each p.data as g (g.name)}<p>{app.t(...(groups[g.name] ?? [g.name, g.name]))} · {fmt.mb(g.bytes)}</p>{/each}
          </div></div>
        {/if}
        {#if p.items?.length}
          <div class="listrow"><span class="tile-icon"><Icon name="bot" /></span><div class="body">
            <h3>{app.t('Integraciones', 'Integrations')}</h3>
            {#each p.items as item (item.file)}<p class="mono">{item.client ? `${item.client} · ` : ''}{item.kind}: {item.file}</p>{/each}
          </div></div>
        {/if}
        <div class="listrow"><span class="tile-icon"><Icon name="key" /></span><div class="body">
          <h3>{app.t('Claves del almacén seguro', 'Secure store keys')}</h3>
          <p>{p.keysError ? `${app.t('No se pudo leer el almacén; se intenta borrar todas las de Unicorn', 'Could not read the store; every Unicorn key is attempted')} (${p.keysError})` : p.keys?.length ? p.keys.join(', ') : app.t('Ninguna', 'None')}</p>
        </div></div>
        <div class="listrow"><span class="tile-icon"><Icon name="terminal" /></span><div class="body">
          <h3>{app.t('Sistema', 'System')}</h3>
          {#if p.path}<p>{app.t('Entrada del PATH', 'PATH entry')}: <span class="mono">{p.path}</span></p>{/if}
          {#if p.schedule}<p>{app.t('Tarea programada de la memoria de sesiones', 'Session memory scheduled task')}</p>{/if}
          {#if p.running?.length}<p>{app.t('Se terminan los procesos en curso', 'Running processes are stopped')}: {p.running.join(', ')}</p>{/if}
          <p>{app.t('Un llama-server que ya estaba en el equipo no se toca.', 'A llama-server that was already on the machine is left alone.')}</p>
        </div></div>
      </div>
    {/if}
    {#snippet actions()}
      <button type="button" class="btn" onclick={() => (confirmUninstall = false)}>{app.t('Cancelar', 'Cancel')}</button>
      <button type="button" class="btn danger" disabled={!preview && !previewError} onclick={uninstall}><Icon name="trash" />{app.t('Desinstalar todo', 'Uninstall everything')}</button>
    {/snippet}
  </Modal>
{/if}

{#if diag}
  {@const d = diag}
  <Modal title={app.t('Diagnóstico', 'Diagnostics')} size="wide" onclose={() => (diag = null)}>
    <div class="log mono">
      <div>unicorn --version: {d.version || app.t('sin respuesta', 'no answer')}</div>
      {#each [[app.t('binario', 'binary'), d.binary], ['manager', d.manager], ['unicorn.toml', d.config], ['stats.json', d.stats], [app.t('acceso directo', 'shortcut'), d.shortcut], [app.t('acceso en el Escritorio', 'desktop shortcut'), d.desktop]] as [name, st]}
        {@const p = st as { path: string; exists: boolean }}
        <div class={p.exists ? '' : 'warn'}>{p.exists ? '✓' : '✗'} {name}: {p.path}</div>
      {/each}
      <div class={d.onPath ? '' : 'warn'}>{d.onPath ? '✓' : '✗'} PATH</div>
      {#each d.models as m (m.name)}<div class={m.present ? '' : 'warn'}>{m.present ? '✓' : '✗'} {m.name}: {m.dir}</div>{/each}
    </div>
    {#snippet actions()}<button type="button" class="btn primary" onclick={() => (diag = null)}>{app.t('Cerrar', 'Close')}</button>{/snippet}
  </Modal>
{/if}

<style>
  .danger-title { color: var(--red) }
</style>
