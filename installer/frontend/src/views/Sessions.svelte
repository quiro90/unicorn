<script lang="ts">
  // Memoria de sesiones: un LLM local (Gemma 4 con llama-server) destila los historiales de los
  // agentes en notas por tema; antes puede intentarlo un proveedor (SessionsCloud.svelte). Acá se
  // activa (descarga, calibración y tarea programada), se ajusta y se revisa lo guardado. Los flags de llama-server están en Avanzado (LlamaArgs.svelte).
  // Todo pasa por el servicio; acá no se abre la base.
  import { onDestroy, untrack } from 'svelte'
  import { app, fmt } from '../lib/app.svelte'
  import { attempt } from '../lib/actions'
  import { Duplicates } from '../lib/duplicates.svelte'
  import { errorText } from '../lib/errors'
  import { ProjectListing } from '../lib/listing.svelte'
  import { Poller } from '../lib/poll'
  import { SESSION_INTERVALS, engineNames, skipReason } from '../lib/sessions'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { SessionsPlan, SessionsStatus, SessionsTopicView } from '../../bindings/github.com/quiro90/unicorn/installer'
  import Metric from '../components/Metric.svelte'
  import Icon from '../components/Icon.svelte'
  import Modal from '../components/Modal.svelte'
  import ConfirmDialog, { type Confirmation } from '../components/ConfirmDialog.svelte'
  import Pager from '../components/Pager.svelte'
  import SpaceCard from '../components/SpaceCard.svelte'
  import AdvancedLink from '../components/AdvancedLink.svelte'
  import ModelChoice from '../components/ModelChoice.svelte'
  import SessionsDuplicates from '../components/SessionsDuplicates.svelte'
  import SessionsTopic from '../components/SessionsTopic.svelte'
  import OperationInline from '../components/OperationInline.svelte'
  import { accelName, engineLabel, originName } from '../lib/llama'
  import { matches } from '../lib/filter'

  let status = $state<SessionsStatus | null>(null)
  let plan = $state<SessionsPlan | null>(null)
  let choice = $state('') // ruta de un llama-server instalado, o '' para descargar la build
  let recommended = $state<string | null>(null) // la opción que propone el plan
  let model = $state('') // nombre en el catálogo del modelo elegido
  let changing = $state(false) // la ventana para cambiar el modelo con la memoria activa
  let interval = $state(15)
  let projectQuery = $state('')
  let topic = $state<SessionsTopicView | null>(null)
  let confirm = $state<Confirmation | null>(null)
  const listing = new ProjectListing((project, filter, offset, limit) => ManagerService.SessionsList(project, filter, offset, limit))
  const poll = new Poller(refresh, 3000)
  const duplicates = new Duplicates({
    analyze: () => ManagerService.SessionsDuplicates(),
    combine: (fingerprints) => ManagerService.SessionsCombine(fingerprints),
    fail: (err) => app.say(errorText(err), true),
  })
  let reviewing = $state(false) // la ventana con el detalle de los repetidos

  const running = $derived(status?.running != null)
  // con una corrida o un cambio esperando su Deshacer no se borra ni se edita: chocarían
  const busy = $derived(running || app.pending.active)
  const enabled = $derived(!!status?.enabled)
  const totals = $derived({
    topics: (status?.projects ?? []).reduce((n, p) => n + p.topics, 0),
    notes: (status?.projects ?? []).reduce((n, p) => n + p.notes, 0),
  })
  // la corrida registra todo proyecto con historiales; se muestran los que tienen temas o están excluidos
  const projects = $derived((status?.projects ?? []).filter((p) => p.topics > 0 || p.excluded))
  const shownProjects = $derived(projects.filter((p) => matches(p.root, projectQuery)))
  const models = $derived(plan?.models ?? [])
  const chosen = $derived(models.find((m) => m.name === model))
  const download = $derived((choice === '' ? plan?.build?.size ?? 0 : 0) + (chosen && !chosen.present ? chosen.size : 0))
  const blockMinutes = $derived(((status?.block_seconds ?? 0) / 60).toFixed(0))

  async function refresh() {
    await attempt(async () => {
      status = await ManagerService.SessionsStatus()
      if (app.state) app.state.sessionsOn = status.enabled
      interval = status.interval || 15
      if (!status.enabled && !plan) await loadPlan()
    })
    poll.keep(running)
  }
  $effect(() => { refresh() })
  $effect(() => { if (running) untrack(() => duplicates.expire()) })
  onDestroy(() => {
    poll.stop()
    duplicates.discard()
  })

  async function loadPlan() {
    plan = await ManagerService.SessionsPlan()
    // un llama-server al día que ya está instalado se usa; si no, se propone la build
    choice = plan.found?.find((s) => !s.old)?.path ?? ''
    recommended = choice === '' && !plan.build ? null : choice
    model = plan.models?.find((m) => m.in_use)?.name ?? plan.recommended.model
  }

  async function call(action: () => Promise<unknown>, done?: string) {
    await attempt(action, done)
    await refresh()
  }

  function ask(title: string, text: string, label: string, action: () => Promise<unknown>, danger = true) {
    confirm = { title, text, label, danger, action }
  }

  function enable() {
    const parts = []
    if (choice === '' && plan?.build) parts.push(`llama.cpp ${plan.build.tag} (${plan.build.accel}): ${fmt.mb(plan.build.size)}`)
    if (chosen && !chosen.present) parts.push(`${chosen.file}: ${fmt.mb(chosen.size)}`)
    const text = (parts.length
      ? app.t(`Se descarga, con versión fija y verificación sha256: ${parts.join(' · ')}. `, `This downloads, pinned and sha256-verified: ${parts.join(' · ')}. `)
      : '') + app.t('Después se calibra llama-server en tu equipo (unos minutos) y se programa la tarea.', 'Then llama-server is calibrated on your machine (a few minutes) and the task is scheduled.')
    // la nube quedó encendida de antes: al volver la memoria, vuelve a enviar
    const cloud = app.state?.cloudOn ? app.t(' Sesiones Cloud quedó activado: volverá a enviar fragmentos a tus proveedores.', ' Cloud Sessions was left on: it will send fragments to your providers again.') : ''
    ask(app.t('¿Activar la memoria de sesiones?', 'Turn session memory on?'), text + cloud, app.t('Activar', 'Turn on'), async () => {
      if (await app.run(app.t('Activando la memoria de sesiones', 'Turning session memory on'), () => ManagerService.SessionsEnable(choice, model, interval), 'memory')) {
        plan = null
        app.op = null // ya activa: la tarjeta pasa a mostrar su estado
      }
      await refresh()
    }, false)
  }

  async function openModels() {
    await attempt(loadPlan)
    changing = true
  }

  // el anterior sigue en uso hasta que el nuevo esté descargado y calibrado
  async function changeModel() {
    changing = false
    const title = chosen?.title ?? ''
    if (await app.run(app.t(`Cambiando a ${title}`, `Switching to ${title}`), () => ManagerService.SessionsSetModel(model), 'memory')) app.op = null
    await refresh()
  }

  // ---- repetidos ----

  async function combine() {
    const removed = await duplicates.apply()
    if (removed !== null) {
      reviewing = false
      app.say(app.t(`Combinado: ${fmt.num(removed)} líneas repetidas menos`, `Combined: ${fmt.num(removed)} fewer repeated lines`))
      if (listing.project) await listing.load()
    }
    // también si falló: pudo haber empezado una corrida
    await refresh()
  }

  // ---- explorar ----

  async function open(root: string) {
    topic = null
    await listing.open(root)
  }

  async function show(id: number) {
    await attempt(async () => (topic = await ManagerService.SessionsTopic(id)))
  }

  // una corrección del popup: se ve enseguida y se guarda a los pocos segundos, salvo que se
  // deshaga (lib/pending.svelte.ts); guardada, se recargan el tema y la lista
  function correct(next: SessionsTopicView, commit: () => Promise<unknown>) {
    const before = topic
    // la vista muestra el cambio solo si quedó agendado
    const scheduled = app.pending.schedule({
      text: app.t('Cambio guardado', 'Change saved'),
      commit: async () => {
        await commit()
        if (topic?.id === next.id) await show(next.id)
        if (listing.project) await listing.load()
      },
      revert: () => {
        if (topic?.id === next.id) topic = before
      },
    })
    if (scheduled) topic = next
  }

  async function forget(kind: string, value: string) {
    await call(() => ManagerService.SessionsForget(kind, value))
    if (kind === 'note' && topic) await show(topic.id)
    if (kind === 'topic') topic = null
    if (listing.project) await listing.load()
  }

  function lastRun(): string {
    const r = status?.last_run
    if (!r) return app.t('Todavía no corrió', 'Has not run yet')
    const when = fmt.date(r.finished || r.started)
    if (r.reason && !r.blocks) return `${when} · ${skipReason(r.reason)}`
    return `${when} · ${r.blocks} ${app.t('bloques', 'blocks')} · ${r.notes} ${app.t('notas', 'notes')}${r.pending ? ` · ${r.pending} ${app.t('pendientes', 'pending')}` : ''}${r.failed ? ` · ${r.failed} ${app.t('fallidos', 'failed')}` : ''}${engineNames(r.engines)}${r.reason ? ` · ${skipReason(r.reason)}` : ''}`
  }
</script>

{#if status?.disabled_now || (!enabled && status?.missing && status?.server)}
  <div class="notice error"><Icon name="info" />{app.t('La memoria de sesiones se desactivó porque falta algo', 'Session memory was turned off because something is missing')}: {status?.missing}. {app.t('Lo guardado sigue intacto: activala de nuevo para volver a descargarlo.', 'What was saved is intact: turn it on again to download it again.')}</div>
{/if}

{#if !enabled}
  <div class="glass card">
    <h2>{app.t('Activar la memoria de sesiones', 'Turn session memory on')}</h2>
    <p>{app.t('Un modelo local (Gemma 4) lee los historiales de tus agentes en segundo plano y guarda lo que se decidió, propuso o quedó pendiente, por tema. Tu agente lo consulta con unicorn recall. Por defecto, nada sale de tu equipo. Usa memoria y procesador mientras corre, con prioridad baja.', 'A local model (Gemma 4) reads your agents’ histories in the background and saves what was decided, proposed or left pending, by topic. Your agent looks it up with unicorn recall. By default, nothing leaves your machine. It uses memory and CPU while it runs, at low priority.')}</p>
    {#if plan}
      <h3 class="step"><span>1</span>{app.t('Motor', 'Engine')}: llama-server</h3>
      <div class="list">
        {#each plan.found ?? [] as s (s.path)}
          <label class="listrow choice">
            <input type="radio" name="server" value={s.path} bind:group={choice} />
            <div class="body"><h3 class="mono">{s.path}</h3><p>{s.build ? `build ${s.build}` : app.t('versión desconocida', 'unknown version')} · {accelName(s.accel)} · {originName(s.origin)}{s.old ? ` · ${app.t('vieja: puede no conocer el modelo', 'old: may not know the model')}` : ''}
              {#if recommended === s.path}<span class="tag">{app.t('Recomendado: ya instalado y al día', 'Recommended: already installed and up to date')}</span>{/if}</p></div>
          </label>
        {/each}
        {#if plan.build}
          <label class="listrow choice">
            <input type="radio" name="server" value="" bind:group={choice} />
            <div class="body"><h3>{app.t('Descargar', 'Download')} llama.cpp {plan.build.tag} · {accelName(plan.build.accel)}</h3><p class="mono">{plan.build.name} · {fmt.mb(plan.build.size)}
              {#if recommended === ''}<span class="tag">{app.t('Recomendado: la build para este equipo', 'Recommended: the build for this machine')}</span>{/if}</p></div>
          </label>
        {/if}
      </div>
      <p class="meta"><button type="button" class="link" onclick={() => app.go('installed', 'programs')}>{app.t('Gestionar en Instalados', 'Manage in Installed')}</button></p>
      <h3 class="step"><span>2</span>{app.t('Modelo', 'Model')}</h3>
      <ModelChoice {models} recommended={plan.recommended} bind:value={model} />
      <h3 class="step"><span>3</span>{app.t('Frecuencia', 'Frequency')}</h3>
      <div class="listrow">
        <span class="tile-icon"><Icon name="clock" /></span>
        <div class="body"><label for="interval-off"><h3>{app.t('Cada cuánto corre', 'How often it runs')}</h3></label><p>{app.t('Procesa las sesiones que quedaron quietas.', 'It processes sessions that went quiet.')}</p></div>
        <select id="interval-off" class="inline" bind:value={interval}>{#each SESSION_INTERVALS as m}<option value={m}>{m} min</option>{/each}</select>
      </div>
      {#if app.op?.place === 'memory'}
        <OperationInline place="memory" />
      {:else}
        <div class="foot">
          {#if download}<small>{app.t('Descarga', 'Download')}: {fmt.mb(download)}</small>{/if}
          <button type="button" class="btn primary" disabled={(choice === '' && !plan.build) || app.busy} onclick={enable}><Icon name="download" />{app.t('Activar', 'Turn on')}</button>
        </div>
      {/if}
    {/if}
  </div>
{:else}
  <div class="glass card strip">
    <span class="dot" class:off={!status?.scheduled}></span>
    <div class="body">
      <h3>{app.t('Activa', 'On')} · {status?.engine ? engineLabel(status.engine) : 'llama-server'} · {status?.model_title || app.t('modelo propio', 'custom model')} · {app.t('cada', 'every')} {status?.interval} min</h3>
      <p class="mono meta">{status?.engine ? `${status.engine.path} · ${originName(status.engine.origin)}` : status?.server}{status?.scheduled ? '' : ` · ${app.t('la tarea programada no está', 'the scheduled task is missing')}`}</p>
    </div>
    <button type="button" class="btn small" disabled={running || app.busy} onclick={openModels}>{app.t('Cambiar modelo', 'Change model')}</button>
    <button type="button" class="btn small" onclick={() => app.go('installed', 'programs')}>{app.t('Cambiar motor', 'Change engine')}</button>
    <button type="button" class="btn small" disabled={running} onclick={() => call(() => ManagerService.SessionsDisable(), app.t('Memoria de sesiones desactivada', 'Session memory turned off'))}>{app.t('Desactivar', 'Turn off')}</button>
  </div>
  <OperationInline place="memory" />
  {#if status?.lighter_model}
    <div class="notice gap"><Icon name="info" /><span>{app.t(`En tu equipo, ${status?.model_title} tarda unos ${blockMinutes} minutos por bloque de conversación. ${status.lighter_model} va bastante más rápido.`, `On your machine, ${status?.model_title} takes about ${blockMinutes} minutes per conversation block. ${status.lighter_model} is much faster.`)}
      <button type="button" class="link" disabled={running || app.busy} onclick={openModels}>{app.t('Cambiar modelo', 'Change model')}</button></span></div>
  {/if}

  <div class="grid four">
    <Metric label={app.t('Temas', 'Topics')} value={fmt.num(totals.topics)} sub={`${fmt.num(status?.projects?.length ?? 0)} ${app.t('proyectos', 'projects')}`} icon="brain" />
    <Metric label={app.t('Notas', 'Notes')} value={fmt.num(totals.notes)} sub={app.t('Una por tema y sesión', 'One per topic and session')} icon="search" />
    <Metric label={app.t('Última corrida', 'Last run')} value={status?.last_run?.status ?? '—'} sub={lastRun()} icon="clock" />
    <Metric label={app.t('Espacio', 'Space')} value={fmt.mb(status?.size_bytes ?? 0)} sub={`${app.t('de', 'of')} ${fmt.num(status?.budget_mb ?? 500)} MB`} icon="database" />
  </div>

  <div class="grid two">
    <div class="glass card">
      <h2>{app.t('Procesar', 'Process')}</h2>
      <p>{app.t('Corre sola en segundo plano: primero lo de hoy y ayer, después lo más viejo. Puede tardar según tu CPU y la cantidad de conversaciones. El modelo local se salta con batería baja o poca memoria libre.', "It runs on its own in the background: today's and yesterday's first, then the oldest. It may take a while depending on your CPU and how many conversations there are. The local model is skipped on low battery or little free memory.")}</p>
      {#if running}<div class="progress-track"><div class="progress-fill busy"></div></div>{/if}
      <p class="meta">{app.t('Cada', 'Every')} {status?.interval} min ·
        <AdvancedLink /></p>
      <div class="foot process">
        {#if running}
          <button type="button" class="btn" onclick={() => call(() => ManagerService.SessionsCancel())}><Icon name="close" />{app.t('Cancelar', 'Cancel')}</button>
        {:else}
          <button type="button" class="btn primary" disabled={duplicates.working !== null} onclick={() => call(() => ManagerService.SessionsRunNow())}><Icon name="spark" />{app.t('Procesar ahora', 'Process now')}</button>
        {/if}
        {#if duplicates.groups.length && !duplicates.expired}
          <button type="button" class="btn" disabled={busy || !duplicates.applicable} onclick={combine}>{duplicates.working === 'combining' ? app.t('Combinando…', 'Combining…') : app.t('Aplicar combinación', 'Apply combination')}</button>
        {:else}
          <button type="button" class="btn" disabled={busy || duplicates.working !== null} onclick={() => duplicates.analyze()}><Icon name="search" />{duplicates.working === 'analyzing' ? app.t('Analizando…', 'Analyzing…') : app.t('Analizar duplicados', 'Analyze duplicates')}</button>
        {/if}
      </div>
      {#if duplicates.analysis}
        <div class="found" role="status">
          {#if !duplicates.analysis.notes}
            <p>{app.t('Todavía no hay notas para analizar.', 'There are no notes to analyze yet.')}</p>
          {:else if !duplicates.groups.length}
            <p>{app.t(`${fmt.num(duplicates.analysis.notes)} notas analizadas: ninguna línea repetida.`, `${fmt.num(duplicates.analysis.notes)} notes analyzed: no repeated lines.`)}</p>
          {:else}
            <button type="button" class="summary" onclick={() => (reviewing = true)}>
              {app.t(`${fmt.num(duplicates.analysis.notes)} notas analizadas · ${fmt.num(duplicates.analysis.redundant)} líneas repetidas`, `${fmt.num(duplicates.analysis.notes)} notes analyzed · ${fmt.num(duplicates.analysis.redundant)} repeated lines`)}
              <small>{app.t(`${fmt.num(duplicates.count('verified'))} grupos comprobados · ${fmt.num(duplicates.count('possible'))} posibles`, `${fmt.num(duplicates.count('verified'))} verified groups · ${fmt.num(duplicates.count('possible'))} possible`)}</small>
            </button>
            <p class="meta">
              <button type="button" class="link" onclick={() => (reviewing = true)}>{app.t('Ver detalles', 'View details')}</button>
              {#if duplicates.expired} · {app.t('La memoria cambió: analizá de nuevo.', 'The memory changed: analyze again.')}
              {:else} · <button type="button" class="link" disabled={busy || duplicates.working !== null} onclick={() => duplicates.analyze()}>{app.t('Analizar de nuevo', 'Analyze again')}</button>{/if}
            </p>
          {/if}
        </div>
      {/if}
    </div>

    <SpaceCard size={status?.size_bytes ?? 0} budgetMb={status?.budget_mb ?? 0} disabled={busy} emptyLabel={app.t('Vaciar', 'Empty')}
      text={app.t('Al pasar el 90 % del tope se olvidan los temas menos usados hasta bajar al 75 %. Lo decidido o pendiente se conserva más.', 'Past 90% of the limit, the least used topics are forgotten until it is back at 75%. What was decided or left pending is kept longer.')}
      onempty={() => ask(
        app.t('¿Vaciar la memoria de sesiones?', 'Empty session memory?'),
        app.t('Se borran todos los temas y notas. Sigue activa y vuelve a procesar desde cero.', 'All topics and notes are deleted. It stays on and processes again from scratch.'),
        app.t('Vaciar', 'Empty'), () => forget('all', ''))} />
  </div>
{/if}

{#if projects.length}
  <div class="glass card">
    <div class="subhead first">
      <h2>{app.t('Proyectos', 'Projects')}</h2>
      <input class="search" type="search" placeholder={app.t('Filtrar proyectos', 'Filter projects')} aria-label={app.t('Filtrar proyectos', 'Filter projects')} bind:value={projectQuery} />
    </div>
    {#if !shownProjects.length}<p>{app.t('Ningún proyecto coincide.', 'No project matches.')}</p>{/if}
    <div class="list">
      {#each shownProjects as p (p.root)}
        <div class="listrow">
          <span class="tile-icon"><Icon name="folder" /></span>
          <div class="body">
            <h3 class="mono">{p.root}</h3>
            <p>{p.excluded ? app.t('Excluido: no se procesa', 'Excluded: not processed') : `${fmt.num(p.topics)} ${app.t('temas', 'topics')} · ${fmt.num(p.notes)} ${app.t('notas', 'notes')}`}</p>
          </div>
          {#if !p.excluded}<button type="button" class="btn small" onclick={() => open(p.root)}><Icon name="search" />{app.t('Ver', 'View')}</button>{/if}
          <button type="button" class="btn small" disabled={running} onclick={() => call(() => ManagerService.SessionsExclude(p.root, !p.excluded))}>
            {p.excluded ? app.t('Incluir', 'Include') : app.t('Excluir', 'Exclude')}
          </button>
          <button type="button" class="btn small danger" disabled={busy} aria-label={app.t('Borrar proyecto', 'Delete project')} onclick={() => ask(
            app.t('¿Borrar lo de este proyecto?', 'Delete this project’s memory?'), p.root,
            app.t('Borrar', 'Delete'), () => forget('project', p.root))}><Icon name="trash" /></button>
        </div>
      {/each}
    </div>
  </div>
{/if}

{#if listing.project}
  <Modal title={app.t('Temas', 'Topics')} subtitle={listing.project} size="large" onclose={() => listing.close()}>
    {#snippet tools()}
      <input class="search" type="search" placeholder={app.t('Buscar por título o tag', 'Search by title or tag')} aria-label={app.t('Buscar por título o tag', 'Search by title or tag')} value={listing.filter} oninput={(e) => listing.search(e.currentTarget.value)} />
    {/snippet}
    {#if listing.data}
      {#if !listing.data.topics?.length}<p>{app.t('Ningún tema coincide.', 'No topic matches.')}</p>{/if}
      <div class="list">
        {#each listing.data.topics ?? [] as t (t.id)}
          <div class="listrow">
            <div class="body">
              <h3>{t.title}</h3>
              <p>{t.updated || app.t('Sin fecha', 'No date')} · {t.notes} {app.t('notas', 'notes')}{t.tags?.length ? ` · ${t.tags.join(', ')}` : ''}</p>
            </div>
            <button type="button" class="btn small" onclick={() => show(t.id)}>{app.t('Abrir', 'Open')}</button>
            <button type="button" class="btn small danger" disabled={busy} aria-label={app.t('Borrar tema', 'Delete topic')} onclick={() => ask(
              app.t('¿Borrar este tema?', 'Delete this topic?'), t.title, app.t('Borrar', 'Delete'), () => forget('topic', String(t.id)))}><Icon name="trash" /></button>
          </div>
        {/each}
      </div>
    {/if}
    {#snippet actions()}<Pager {listing} />{/snippet}
  </Modal>
{/if}


{#if changing && plan}
  <Modal title={app.t('Modelo local', 'Local model')} onclose={() => (changing = false)}>
    <ModelChoice {models} recommended={plan.recommended} bind:value={model} />
    <p class="meta plain">{app.t('Se calibra en tu equipo (unos minutos). Si algo falla, sigue el modelo actual. El archivo anterior se conserva: se borra desde Instalados.', 'It is calibrated on your machine (a few minutes). If something fails, the current model stays. The previous file is kept: delete it from Installed.')}</p>
    {#snippet actions()}
      {#if chosen && !chosen.present}<small>{app.t('Descarga', 'Download')}: {fmt.mb(chosen.size)} · huggingface.co</small>{/if}
      <button type="button" class="btn" onclick={() => (changing = false)}>{app.t('Cancelar', 'Cancel')}</button>
      <button type="button" class="btn primary" disabled={!chosen || chosen.in_use || app.busy} onclick={changeModel}>{chosen && !chosen.present ? app.t('Descargar y usar', 'Download and use') : app.t('Usar', 'Use')}</button>
    {/snippet}
  </Modal>
{/if}

{#if topic}
  <SessionsTopic view={topic} {busy} onsave={correct} onforget={(note) => forget('note', String(note))} onclose={() => (topic = null)} />
{/if}

{#if reviewing && duplicates.analysis}
  <SessionsDuplicates {duplicates} disabled={busy} onapply={combine} onclose={() => (reviewing = false)} />
{/if}

<ConfirmDialog bind:request={confirm} />

<style>
  .choice { cursor: pointer }
  .choice .tag { margin-left: 6px }
  .step { display: flex; align-items: center; gap: 8px; margin-top: 14px }
  .step span { display: inline-grid; place-items: center; width: 20px; height: 20px; border-radius: 50%; background: #d9f5eb; color: #0b5144; font-size: 11px }
  :global(.dark) .step span { background: #1f4a40; color: #c7ede1 }
  .strip { display: flex; align-items: center; gap: 12px }
  .strip .body { flex: 1; min-width: 0 }
  .strip .dot { width: 10px; height: 10px; border-radius: 50%; background: #2fb589; flex: none }
  .notice.gap { margin-top: 14px }
  .plain { word-break: normal; margin-top: 12px }
  .strip .dot.off { background: #d99a2b }
  .subhead.first { margin-top: 0 }
  .process { flex-wrap: wrap; justify-content: flex-start }
  .found { margin-top: 12px }
  .summary { width: 100%; padding: 9px 11px; border: 1px solid var(--line); border-radius: 10px; background: none; color: inherit; font: inherit; font-size: 12px; text-align: left; cursor: pointer }
  .summary small { display: block; margin-top: 2px; color: var(--muted) }
</style>
