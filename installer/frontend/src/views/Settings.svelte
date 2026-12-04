<script lang="ts">
  import { app, type Lang } from '../lib/app.svelte'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { Diagnostics } from '../../bindings/github.com/quiro90/unicorn/installer'
  import { reapply, setPath, setShortcut } from '../lib/actions'
  import Heading from './Heading.svelte'
  import Icon from '../components/Icon.svelte'
  import Toggle from '../components/Toggle.svelte'
  import Modal from '../components/Modal.svelte'

  let diag = $state<Diagnostics | null>(null)
  let confirmUninstall = $state(false)
  const s = $derived(app.state)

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
      <div class="listrow">
        <span class="tile-icon"><Icon name="terminal" /></span>
        <div class="body"><h3>{app.t('PATH del usuario', 'User PATH')}</h3><p>{app.t('Desactivado: unicorn no se encuentra desde la terminal.', 'Off: unicorn is not found from the terminal.')}</p></div>
        <Toggle on={s?.onPath ?? false} label={app.t('PATH del usuario', 'User PATH')} onchange={setPath} />
      </div>
      <div class="listrow">
        <span class="tile-icon"><Icon name="link" /></span>
        <div class="body"><h3>{app.t('Acceso directo al Manager', 'Manager shortcut')}</h3><p>{app.t('En el menú del sistema.', 'In the system menu.')}</p></div>
        <Toggle on={s?.shortcut ?? false} label={app.t('Acceso directo', 'Shortcut')} onchange={setShortcut} />
      </div>
    </div>
  </div>

  <div class="glass card">
    <h2>{app.t('Mantenimiento', 'Maintenance')}</h2>
    <div class="list">
      <div class="listrow soon-box" aria-disabled="true">
        <span class="tile-icon"><Icon name="refresh" /></span>
        <div class="body"><h3>{app.t('Actualizaciones', 'Updates')}</h3><p>{app.t('Verificar y descargar versiones nuevas del motor y del Manager.', 'Check and download new versions of the engine and the Manager.')}</p></div>
        <span class="soon-tag">{app.t('Próximamente', 'Soon')}</span>
      </div>
      <div class="listrow soon-box" aria-disabled="true">
        <span class="tile-icon"><Icon name="spark" /></span>
        <div class="body"><h3>{app.t('Avisar cuando haya una versión nueva', 'Notify about new versions')}</h3><p>{app.t('Aviso dentro del Manager.', 'Notice inside the Manager.')}</p></div>
        <Toggle on={false} label={app.t('Avisos de actualización', 'Update notices')} disabled onchange={() => {}} />
      </div>
      <button type="button" class="listrow button" onclick={reapply}>
        <span class="tile-icon"><Icon name="refresh" /></span>
        <div class="body"><h3>{app.t('Reaplicar instalación', 'Reapply installation')}</h3><p>{app.t('Vuelve a copiar el binario, la skill y los hooks y verifica los modelos, con la configuración actual.', 'Copies the binary, skill and hooks again and verifies the models, with the current configuration.')}</p></div><Icon name="chevron" />
      </button>
      <button type="button" class="listrow button" onclick={showDiagnostics}>
        <span class="tile-icon"><Icon name="terminal" /></span>
        <div class="body"><h3>{app.t('Diagnóstico', 'Diagnostics')}</h3><p>{app.t('Versión del CLI, rutas y modelos; solo lectura.', 'CLI version, paths and models; read only.')}</p></div><Icon name="chevron" />
      </button>
    </div>
    <div class="section-title"><h2 style="color:var(--red)">{app.t('Desinstalar Unicorn', 'Uninstall Unicorn')}</h2></div>
    <p>{app.t('Quita skills, hooks, claves, PATH, acceso directo y la carpeta de Unicorn con sus modelos.', 'Removes skills, hooks, keys, PATH, shortcut and the Unicorn folder with its models.')}</p>
    <div class="foot"><button type="button" class="btn danger" onclick={() => (confirmUninstall = true)}><Icon name="trash" />{app.t('Desinstalar', 'Uninstall')}</button></div>
  </div>
</div>

{#if confirmUninstall}
  <Modal title={app.t('¿Desinstalar Unicorn?', 'Uninstall Unicorn?')} onclose={() => (confirmUninstall = false)}>
    <p>{app.t('Se quitan las skills y los hooks de todos los agentes, las claves del almacén seguro, la entrada del PATH, el acceso directo y', 'This removes the skills and hooks from every agent, the keys from the secure store, the PATH entry, the shortcut and')} <span class="mono">{s?.home}</span>. {app.t('No se puede deshacer.', 'It cannot be undone.')}</p>
    {#snippet actions()}
      <button type="button" class="btn" onclick={() => (confirmUninstall = false)}>{app.t('Cancelar', 'Cancel')}</button>
      <button type="button" class="btn danger" onclick={uninstall}><Icon name="trash" />{app.t('Desinstalar todo', 'Uninstall everything')}</button>
    {/snippet}
  </Modal>
{/if}

{#if diag}
  {@const d = diag}
  <Modal title={app.t('Diagnóstico', 'Diagnostics')} wide onclose={() => (diag = null)}>
    <div class="log mono">
      <div>unicorn --version: {d.version || app.t('sin respuesta', 'no answer')}</div>
      {#each [[app.t('binario', 'binary'), d.binary], ['manager', d.manager], ['unicorn.toml', d.config], ['stats.json', d.stats], [app.t('acceso directo', 'shortcut'), d.shortcut]] as [name, st]}
        {@const p = st as { path: string; exists: boolean }}
        <div class={p.exists ? '' : 'warn'}>{p.exists ? '✓' : '✗'} {name}: {p.path}</div>
      {/each}
      <div class={d.onPath ? '' : 'warn'}>{d.onPath ? '✓' : '✗'} PATH</div>
      {#each d.models as m (m.name)}<div class={m.present ? '' : 'warn'}>{m.present ? '✓' : '✗'} {m.name}: {m.dir}</div>{/each}
    </div>
    {#snippet actions()}<button type="button" class="btn primary" onclick={() => (diag = null)}>{app.t('Cerrar', 'Close')}</button>{/snippet}
  </Modal>
{/if}
