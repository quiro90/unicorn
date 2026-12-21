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

  // keep es lo marcado para conservar; todo marcado por defecto: borrar datos es lo que se elige.
  // Borrar los restos de versiones anteriores empieza desmarcado.
  let keep = $state<UninstallKeep>(keepAll())

  // casillas de conservar, con su grupo de datos de UninstallPreview (uninstall.go dataGroup)
  type KeepKey = Exclude<keyof UninstallKeep, 'cleanLegacy'>
  const keepRows: { key: KeepKey; title: [string, string]; text: [string, string] }[] = [
    { key: 'memory', title: ['Relación de archivos', 'File relations'], text: ['Qué archivos se usan juntos, aprendido de Git y del uso.', 'Which files are used together, learned from Git and use.'] },
    { key: 'config', title: ['Configuración', 'Configuration'], text: ['unicorn.toml (idioma y opciones avanzadas).', 'unicorn.toml (language and advanced options).'] },
    { key: 'models', title: ['Modelos', 'Models'], text: ['Los modelos Blink (código y multilingüe).', 'The Blink models (code and multilingual).'] },
    { key: 'stats', title: ['Métricas', 'Metrics'], text: ['Estadísticas de uso por proyecto.', 'Usage statistics per project.'] },
  ]

  function keepAll(): UninstallKeep {
    return { stats: true, memory: true, models: true, config: true, cleanLegacy: false }
  }

  function groupBytes(p: UninstallPreview, group: string): number {
    return p.data?.find((g) => g.name === group)?.bytes ?? 0
  }

  // hasLegacy: quedaron archivos (incluso de 0 bytes) o la tarea programada de una versión anterior
  const hasLegacy = (p: UninstallPreview) => p.legacyTask || !!p.data?.some((g) => g.name === 'legacy')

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
    const chosen = { ...keep, cleanLegacy: keep.cleanLegacy && !!preview && hasLegacy(preview) }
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
    <p>{app.t('Quita programas, PATH, accesos directos, skills y hooks. Antes de confirmar elegís si conservar la relación de archivos, la configuración, los modelos y las métricas; viene todo marcado.', 'Removes programs, PATH, shortcuts, skills and hooks. Before confirming you choose whether to keep file relations, configuration, models and metrics; everything starts checked.')}</p>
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
      <p>{app.t('Lo marcado queda en', 'What is checked stays in')} <span class="mono">{p.home}</span> {app.t('y una nueva instalación lo usa; lo demás se borra. No se puede deshacer.', 'and a new installation uses it; the rest is removed. It cannot be undone.')}</p>
      <h3 class="group-title">{app.t('Conservar', 'Keep')}</h3>
      <div class="list">
        {#each keepRows as row (row.key)}
          <label class="listrow keep">
            <input type="checkbox" bind:checked={keep[row.key]} />
            <div class="body">
              <h3>{app.t(...row.title)} · {fmt.mb(groupBytes(p, row.key))}</h3>
              <p>{app.t(...row.text)}</p>
            </div>
          </label>
        {/each}
      </div>
      {#if hasLegacy(p)}
        <h3 class="group-title">{app.t('Restos de versiones anteriores', 'Leftovers from earlier versions')}</h3>
        <div class="list">
          <label class="listrow keep">
            <input type="checkbox" bind:checked={keep.cleanLegacy} />
            <div class="body">
              <h3>{app.t('Borrar restos de versiones anteriores', 'Delete leftovers from earlier versions')}{#if groupBytes(p, 'legacy')} · {fmt.mb(groupBytes(p, 'legacy'))}{/if}</h3>
              <p>{app.t('Memoria de sesiones, Gemma, llama-server, apis.toml y la caché web que esta versión ya no usa', 'Session memory, Gemma, llama-server, apis.toml and the web cache this version no longer uses')}{#if p.legacyTask}{app.t(', y la tarea programada de la memoria de sesiones', ', and the session memory scheduled task')}{/if}. {app.t('Sin marcar, quedan como están.', 'Unchecked, they stay as they are.')}</p>
              <p>{app.t('Las claves que guardaron esas versiones no se tocan: se borran desde el administrador de credenciales del sistema (servicio «unicorn»).', 'The keys those versions saved are not touched: delete them from the system credential manager (service “unicorn”).')}</p>
            </div>
          </label>
        </div>
      {/if}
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
          {#if p.running?.length}<p>{app.t('Se termina la exploración en curso', 'The running exploration is stopped')}: {p.running.join(', ')}</p>{/if}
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
