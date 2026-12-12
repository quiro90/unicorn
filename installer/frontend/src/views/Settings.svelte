<script lang="ts">
  import { app, fmt, type Lang } from '../lib/app.svelte'
  import { errorText } from '../lib/errors'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { Diagnostics, UninstallKeep, UninstallPreview } from '../../bindings/github.com/quiro90/unicorn/installer'
  import { reapply } from '../lib/actions'
  import Heading from './Heading.svelte'
  import Icon from '../components/Icon.svelte'
  import Modal from '../components/Modal.svelte'
  import OperationInline from '../components/OperationInline.svelte'

  let diag = $state<Diagnostics | null>(null)
  let confirmUninstall = $state(false)
  let preview = $state<UninstallPreview | null>(null)
  let previewError = $state('')
  const s = $derived(app.state)

  // keep es lo marcado para conservar; todo marcado por defecto: borrar datos es lo que se elige
  let keep = $state<UninstallKeep>(keepAll())

  // casillas de conservar: el grupo de datos de UninstallPreview (uninstall.go dataGroup), o
  // ninguno para las claves, que están en el almacén seguro
  const keepRows: { key: keyof UninstallKeep; group: string; title: [string, string]; text: [string, string] }[] = [
    { key: 'memory', group: 'memory', title: ['Memoria', 'Memory'], text: ['Memoria de archivos y notas de la memoria de sesiones.', 'File memory and session memory notes.'] },
    { key: 'config', group: 'config', title: ['Configuración', 'Configuration'], text: ['unicorn.toml (opciones avanzadas), apis.toml, intervalo y calibración de la memoria de sesiones.', 'unicorn.toml (advanced options), apis.toml, session memory interval and calibration.'] },
    { key: 'models', group: 'models', title: ['Modelos', 'Models'], text: ['Blink, Gemma y los llama-server descargados por Unicorn.', 'Blink, Gemma and the llama-server builds downloaded by Unicorn.'] },
    { key: 'stats', group: 'stats', title: ['Métricas', 'Metrics'], text: ['Estadísticas de uso por proyecto.', 'Usage statistics per project.'] },
    { key: 'keys', group: '', title: ['Claves de Servicios API', 'API Services keys'], text: ['Quedan en el almacén seguro del sistema.', 'They stay in the system secure store.'] },
    { key: 'sessionKeys', group: '', title: ['Claves de memoria (Sesiones Cloud)', 'Memory keys (Cloud Sessions)'], text: ['Quedan en el almacén seguro del sistema.', 'They stay in the system secure store.'] },
  ]

  function keepAll(): UninstallKeep {
    return { stats: true, keys: true, sessionKeys: true, memory: true, models: true, config: true }
  }

  // las de memoria se ofrecen solo si hay alguna, o si no se pudo saber
  function offered(p: UninstallPreview, key: keyof UninstallKeep): boolean {
    return key !== 'sessionKeys' || !!p.keysError || !!p.sessionKeys?.length
  }

  function groupBytes(p: UninstallPreview, group: string): number {
    return p.data?.find((g) => g.name === group)?.bytes ?? 0
  }

  function keysText(p: UninstallPreview, ids: string[] | null): string {
    if (p.keysError) return `${app.t('No se pudo leer el almacén; si no se conservan, se intenta borrarlas todas', 'Could not read the store; if not kept, all of them are attempted')} (${p.keysError})`
    return ids?.length ? ids.join(', ') : app.t('Ninguna guardada', 'None stored')
  }

  async function askUninstall() {
    confirmUninstall = true
    keep = keepAll()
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
    const chosen = { ...keep, sessionKeys: keep.sessionKeys && (!preview || offered(preview, 'sessionKeys')) }
    if (await app.run(app.t('Desinstalando Unicorn', 'Uninstalling Unicorn'), () => ManagerService.Uninstall(chosen), 'settings')) {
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
      <button type="button" class="listrow button" aria-disabled={app.busy} onclick={reapply}>
        <span class="tile-icon"><Icon name="refresh" /></span>
        <div class="body"><h3>{app.t('Reaplicar instalación', 'Reapply installation')}</h3><p>{app.t('Reparación completa con la configuración actual: detiene el motor, vuelve a copiar los binarios, el PATH, los accesos directos elegidos, la skill y los hooks, y verifica los modelos.', 'Full repair with the current configuration: stops the engine, copies the binaries, PATH, chosen shortcuts, skill and hooks again, and verifies the models.')}</p></div><Icon name="chevron" />
      </button>
      <button type="button" class="listrow button" onclick={showDiagnostics}>
        <span class="tile-icon"><Icon name="terminal" /></span>
        <div class="body"><h3>{app.t('Diagnóstico', 'Diagnostics')}</h3><p>{app.t('Versión del CLI, rutas y modelos; solo lectura.', 'CLI version, paths and models; read only.')}</p></div><Icon name="chevron" />
      </button>
    </div>
    <div class="section-title"><h2 class="danger-title">{app.t('Desinstalar Unicorn', 'Uninstall Unicorn')}</h2></div>
    <p>{app.t('Quita programas, PATH, accesos directos, la tarea programada, skills y hooks. Antes de confirmar elegís si conservar memoria, configuración, modelos, métricas y claves; viene todo marcado.', 'Removes programs, PATH, shortcuts, the scheduled task, skills and hooks. Before confirming you choose whether to keep memory, configuration, models, metrics and keys; everything starts checked.')}</p>
    <div class="foot"><button type="button" class="btn danger" disabled={app.busy} onclick={askUninstall}><Icon name="trash" />{app.t('Desinstalar', 'Uninstall')}</button></div>
    <OperationInline place="settings" />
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
      <p>{app.t('Lo marcado queda en', 'What is checked stays in')} <span class="mono">{p.home}</span> {app.t('(las claves, en el almacén seguro) y una nueva instalación lo usa; lo demás se borra. No se puede deshacer.', '(keys, in the secure store) and a new installation uses it; the rest is removed. It cannot be undone.')}</p>
      <h3 class="group-title">{app.t('Conservar', 'Keep')}</h3>
      <div class="list">
        {#each keepRows.filter((row) => offered(p, row.key)) as row (row.key)}
          <label class="listrow keep">
            <input type="checkbox" bind:checked={keep[row.key]} />
            <div class="body">
              <h3>{app.t(...row.title)}{#if row.group} · {fmt.mb(groupBytes(p, row.group))}{/if}</h3>
              <p>{app.t(...row.text)}</p>
              {#if row.key === 'keys' || row.key === 'sessionKeys'}<p class="mono">{keysText(p, p[row.key])}</p>{/if}
            </div>
          </label>
        {/each}
      </div>
      <h3 class="group-title">{app.t('Siempre se quita', 'Always removed')}</h3>
      <div class="list">
        <div class="listrow"><span class="tile-icon"><Icon name="folder" /></span><div class="body">
          <h3>{app.t('Programas, registro y cachés', 'Programs, registry and caches')}{#if groupBytes(p, 'always')} · {fmt.mb(groupBytes(p, 'always'))}{/if}</h3>
          <p>{app.t('unicorn y este Manager, el registro de la instalación, cachés y registros temporales.', 'unicorn and this Manager, the installation registry, caches and temporary logs.')}</p>
        </div></div>
        {#if p.items?.length}
          <div class="listrow"><span class="tile-icon"><Icon name="bot" /></span><div class="body">
            <h3>{app.t('Integraciones y accesos directos', 'Integrations and shortcuts')}</h3>
            {#each p.items as item (`${item.client}|${item.kind}|${item.file}`)}<p class="mono">{item.client ? `${item.client} · ` : ''}{item.kind}: {item.file}</p>{/each}
          </div></div>
        {/if}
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
      <button type="button" class="btn danger" disabled={(!preview && !previewError) || app.busy} onclick={uninstall}><Icon name="trash" />{app.t('Desinstalar', 'Uninstall')}</button>
    {/snippet}
  </Modal>
{/if}

{#if diag}
  {@const d = diag}
  <Modal title={app.t('Diagnóstico', 'Diagnostics')} size="wide" onclose={() => (diag = null)}>
    <div class="log mono">
      <div>unicorn --version: {d.version || app.t('sin respuesta', 'no answer')}</div>
      {#each [[app.t('binario', 'binary'), d.binary], ['manager', d.manager], ['unicorn.toml', d.config], ['stats.json', d.stats]] as [name, st]}
        {@const p = st as { path: string; exists: boolean }}
        <div class={p.exists ? '' : 'warn'}>{p.exists ? '✓' : '✗'} {name}: {p.path}</div>
      {/each}
      {#each [[app.t('acceso en el menú', 'menu shortcut'), d.shortcut, d.shortcuts?.menu], [app.t('acceso en el Escritorio', 'desktop shortcut'), d.desktop, d.shortcuts?.desktop]] as [name, st, chosen]}
        {@const p = st as { path: string; exists: boolean }}
        {#if chosen}
          <div class={p.exists ? '' : 'warn'}>{p.exists ? '✓' : '✗'} {name}: {p.path}</div>
        {:else}
          <div>– {name}: {app.t('no elegido', 'not chosen')}</div>
        {/if}
      {/each}
      <div class={d.onPath ? '' : 'warn'}>{d.onPath ? '✓' : '✗'} PATH</div>
      {#each d.models as m (m.name)}<div class={m.present ? '' : 'warn'}>{m.present ? '✓' : '✗'} {m.name}: {m.dir}</div>{/each}
    </div>
    {#snippet actions()}<button type="button" class="btn primary" onclick={() => (diag = null)}>{app.t('Cerrar', 'Close')}</button>{/snippet}
  </Modal>
{/if}

<style>
  .danger-title { color: var(--red) }
  .group-title { margin: 14px 0 6px; font-size: 13px; color: var(--muted) }
  .keep { cursor: pointer; align-items: flex-start }
  .keep input { margin: 4px 4px 0 0; width: 16px; height: 16px; accent-color: var(--deep); flex: none }
</style>
