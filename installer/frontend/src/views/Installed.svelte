<script lang="ts">
  // Instalados: lo que Unicorn tiene en el equipo y qué se puede hacer con cada cosa. Los Blink
  // son requeridos (se revisan, no se borran); Gemma y los llama-server propios se borran, y si
  // la memoria de sesiones los usa, borrarlos la desactiva (lo guardado queda). Un llama-server
  // que no bajó Unicorn se puede usar, nunca borrar.
  import { app, fmt } from '../lib/app.svelte'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { Diagnostics, LlamaInventory, LlamaServer, PlanModel, SessionsPlan, SessionsStatus } from '../../bindings/github.com/quiro90/unicorn/installer'
  import { attempt, verifyModels } from '../lib/actions'
  import { accelName, originName } from '../lib/llama'
  import Heading from './Heading.svelte'
  import Note from '../components/Note.svelte'
  import Icon from '../components/Icon.svelte'
  import ConfirmDialog, { type Confirmation } from '../components/ConfirmDialog.svelte'
  import Tabs from '../components/Tabs.svelte'
  import OperationInline from '../components/OperationInline.svelte'

  const TABS = ['models', 'programs'] as const
  let tab = $state(app.takeTab(TABS, 'models'))
  let diag = $state<Diagnostics | null>(null)
  let plan = $state<SessionsPlan | null>(null)
  let status = $state<SessionsStatus | null>(null)
  let inventory = $state<LlamaInventory | null>(null)
  let confirm = $state<Confirmation | null>(null)

  const enabled = $derived(!!status?.enabled)
  const running = $derived(status?.running != null)
  const blink = $derived((diag?.models ?? []).filter((m) => !m.sessions))
  const purpose: Record<string, [string, string]> = {
    'blink-code-16m': ['Código', 'Code'],
    'blink-multilingual-64m': ['Texto, documentos y web, multilingüe', 'Text, docs and web, multilingual'],
  }

  async function refresh() {
    await attempt(async () => {
      ;[diag, plan, status, inventory] = await Promise.all([
        ManagerService.Diagnostics(), ManagerService.SessionsPlan(), ManagerService.SessionsStatus(), ManagerService.LlamaList(),
      ])
    })
  }
  $effect(() => { refresh() })

  // lo confirmado cambia lo instalado: después se relee la página
  function ask(title: string, text: string, label: string, action: () => Promise<unknown>, danger = true) {
    confirm = { title, text, label, danger, action: async () => { await action(); await refresh() } }
  }

  async function verify() {
    await verifyModels()
    await refresh()
  }

  const turnsOff = app.t(' La memoria de sesiones se desactiva; las notas guardadas se conservan.', ' Session memory is turned off; saved notes are kept.')

  function removeModel(m: PlanModel) {
    ask(app.t(`¿Borrar ${m.title}?`, `Delete ${m.title}?`),
      app.t(`Se borra ${m.file} (${fmt.mb(m.size)}).`, `${m.file} (${fmt.mb(m.size)}) is deleted.`) + (enabled && m.in_use ? turnsOff : ''),
      app.t('Borrar', 'Delete'), () => attempt(() => ManagerService.SessionsRemoveModel(m.name), app.t('Modelo borrado', 'Model deleted')))
  }

  function use(s: LlamaServer) {
    ask(app.t('¿Usar este llama-server?', 'Use this llama-server?'),
      `${s.path}. ` + app.t('Conviene calibrar de nuevo: los flags dependen del servidor y de la aceleración (unos minutos).', 'Calibrating again is advised: the flags depend on the server and the acceleration (a few minutes).'),
      app.t('Usar y calibrar', 'Use and calibrate'), async () => {
        // sin el servidor nuevo guardado, calibrar mediría el anterior
        if (!(await attempt(() => ManagerService.SessionsSetServer(s.path)))) return
        await app.run(app.t('Calibrando llama-server', 'Calibrating llama-server'), () => ManagerService.SessionsRecalibrate(), 'installed')
      }, false)
  }

  function remove(s: LlamaServer) {
    const inUse = isInUse(s)
    ask(app.t('¿Borrar este llama-server?', 'Delete this llama-server?'),
      app.t(`Se borra la carpeta de la build ${accelName(s.accel)} que bajó Unicorn.`, `The ${accelName(s.accel)} build folder Unicorn downloaded is deleted.`) + (inUse && enabled ? turnsOff : ''),
      app.t('Borrar', 'Delete'), () => attempt(() => ManagerService.LlamaRemove(s.path), app.t('llama-server borrado', 'llama-server deleted')))
  }

  function download(accel: string, name: string, size: number) {
    ask(app.t('¿Descargar llama.cpp?', 'Download llama.cpp?'),
      app.t(`Se descarga ${name} (${fmt.mb(size)}), con versión fija y verificación sha256.`, `This downloads ${name} (${fmt.mb(size)}), pinned and sha256-verified.`),
      app.t('Descargar', 'Download'), () => app.run(app.t('Descargando llama.cpp', 'Downloading llama.cpp'), () => ManagerService.LlamaDownload(accel), 'installed'), false)
  }

  const isInUse = (s: LlamaServer) => !!inventory?.in_use && s.path.toLowerCase() === inventory.in_use.toLowerCase()
</script>

<Heading eyebrow={app.t('En tu equipo', 'On your machine')} title={app.t('Instalados', 'Installed')}
  text={app.t('Los modelos y programas que usa Unicorn, dónde están y qué se puede hacer con cada uno.', 'The models and programs Unicorn uses, where they are and what you can do with each.')}>
  {#snippet action()}
    {#if tab === 'models'}<button type="button" class="btn" disabled={app.busy} onclick={verify}><Icon name="refresh" />{app.t('Revisar modelos', 'Check models')}</button>
    {:else}<button type="button" class="btn" onclick={refresh}><Icon name="refresh" />{app.t('Recargar lista', 'Reload list')}</button>{/if}
  {/snippet}
</Heading>

<Tabs bind:value={tab} tabs={[
  { id: 'models', icon: 'database', label: app.t('Modelos', 'Models') },
  { id: 'programs', icon: 'terminal', label: app.t('Programas', 'Programs') },
]} />
<OperationInline place="installed" />

{#if tab === 'models'}
  <Note>{app.t('Revisar comprueba el SHA-256 de los Blink contra la revisión fija del catálogo y descarga lo que falte o no coincida.', 'Check verifies the Blink SHA-256 against the pinned catalog revision and downloads what is missing or wrong.')}</Note>
  <div class="grid two">
    {#each blink as m (m.name)}
      <div class="glass card">
        <div class="chart-head"><span class="tile-icon"><Icon name="database" /></span>
          <span class="tags">
            <span class="tag neutral">{app.t('Requerido', 'Required')}</span>
            <span class="tag" class:warn={!m.present}>{m.present ? app.t('Descargado', 'Downloaded') : app.t('Falta o incompleto', 'Missing or incomplete')}</span>
          </span></div>
        <h2>{m.name}</h2>
        <p>{app.t(...(purpose[m.name] ?? ['', '']))} · {fmt.mb(m.bytes)} · {m.license}</p>
        <div class="list details">
          <div class="listrow"><div class="body"><h3>{app.t('Carpeta', 'Folder')}</h3><p class="mono">{m.dir}</p></div></div>
          <div class="listrow"><div class="body"><h3>{app.t('Integridad', 'Integrity')}</h3><p>SHA-256 · {app.t('revisión fija de Hugging Face', 'pinned Hugging Face revision')}</p></div></div>
        </div>
      </div>
    {/each}

    {#each plan?.models ?? [] as m (m.name)}
      <div class="glass card">
        <div class="chart-head"><span class="tile-icon"><Icon name="brain" /></span>
          <span class="tags">
            {#if enabled && m.in_use}<span class="tag neutral">{app.t('En uso por la memoria de sesiones', 'Used by session memory')}</span>{/if}
            <span class="tag" class:neutral={!m.present}>{m.present ? app.t('Descargado', 'Downloaded') : app.t('No descargado', 'Not downloaded')}</span>
          </span></div>
        <h2>{m.title}</h2>
        <p>{app.t('Notas de la memoria de sesiones', 'Session memory notes')} · {fmt.mb(m.size)} · Apache-2.0</p>
        <div class="list details">
          <div class="listrow"><div class="body"><h3>{app.t('Archivo', 'File')}</h3><p class="mono">{m.path}</p></div></div>
          <div class="listrow"><div class="body"><h3>{app.t('Integridad', 'Integrity')}</h3><p>SHA-256 · {app.t('se verifica al descargarlo y al elegirlo', 'checked when downloaded and when chosen')}</p></div></div>
        </div>
        <div class="foot">
          {#if m.present}
            <button type="button" class="btn danger" disabled={running} onclick={() => removeModel(m)}><Icon name="trash" />{app.t('Borrar', 'Delete')}</button>
          {:else}
            <button type="button" class="btn" onclick={() => app.go('memory', 'sessions')}><Icon name="arrow" />{enabled ? app.t('Elegir en Sesiones', 'Choose in Sessions') : app.t('Activar la memoria de sesiones', 'Turn session memory on')}</button>
          {/if}
        </div>
      </div>
    {/each}
  </div>
{:else}
  <Note>{app.t('llama-server (llama.cpp) corre Gemma para la memoria de sesiones. Se usa uno a la vez; los que no bajó Unicorn se pueden usar pero no se borran desde acá.', 'llama-server (llama.cpp) runs Gemma for session memory. One is used at a time; those Unicorn did not download can be used but are not deleted from here.')}</Note>
  <div class="glass card">
    <h2>llama-server</h2>
    {#if inventory && !inventory.servers?.length}<p>{app.t('No se encontró ninguno. Descargá una build abajo o activá la memoria de sesiones.', 'None found. Download a build below or turn session memory on.')}</p>{/if}
    <div class="list">
      {#each inventory?.servers ?? [] as s (s.path)}
        <div class="listrow">
          <span class="tile-icon"><Icon name="terminal" /></span>
          <div class="body">
            <h3 class="mono">{s.path}</h3>
            <p>
              {s.build ? `build ${s.build}` : app.t('versión desconocida', 'unknown version')} · {accelName(s.accel)} · {originName(s.origin)}
              {#if isInUse(s)}<span class="tag">{app.t('En uso', 'In use')}</span>{/if}
              {#if s.old}<span class="tag warn">{app.t('Vieja: puede no conocer el modelo', 'Old: may not know the model')}</span>{/if}
            </p>
          </div>
          {#if enabled && !isInUse(s)}<button type="button" class="btn small" disabled={running || app.busy} onclick={() => use(s)}>{app.t('Usar este', 'Use this')}</button>{/if}
          {#if s.own}<button type="button" class="btn small danger" disabled={running} aria-label={app.t('Borrar', 'Delete')} onclick={() => remove(s)}><Icon name="trash" /></button>{/if}
        </div>
      {/each}
    </div>
  </div>

  {#if inventory?.builds?.some((b) => !b.installed)}
    <div class="glass card">
      <h2>{app.t('Descargar llama.cpp', 'Download llama.cpp')}</h2>
      <p>{app.t('Builds de los releases oficiales de llama.cpp para este equipo, con versión fija y verificación sha256.', 'Builds from the official llama.cpp releases for this machine, pinned and sha256-verified.')}</p>
      <div class="list">
        {#each inventory.builds.filter((b) => !b.installed) as b (b.name)}
          <div class="listrow">
            <span class="tile-icon"><Icon name="download" /></span>
            <div class="body">
              <h3>llama.cpp {b.tag} · {accelName(b.accel)} {#if b.recommended}<span class="tag">{app.t('Recomendada', 'Recommended')}</span>{/if}</h3>
              <p class="mono">{b.name} · {fmt.mb(b.size)}</p>
            </div>
            <button type="button" class="btn small" disabled={app.busy} onclick={() => download(b.accel, b.name, b.size)}>{app.t('Descargar', 'Download')}</button>
          </div>
        {/each}
      </div>
    </div>
  {/if}
{/if}

<ConfirmDialog bind:request={confirm} />

<style>
  .chart-head + h2 { margin-top: 12px }
  .details { margin-top: 8px }
  .tags { display: flex; gap: 6px }
  .body p .tag { margin-left: 6px }
</style>
