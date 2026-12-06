<script lang="ts">
  // Memoria de sesiones: un LLM local (Gemma 4 E4B con llama-server) destila los historiales de
  // los agentes en notas por tema. Acá se activa (descarga, calibración y tarea programada), se
  // ajusta y se revisa lo guardado. Todo pasa por el servicio; acá no se abre la base.
  import { onDestroy } from 'svelte'
  import { app, errorText, fmt } from '../lib/app.svelte'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { SessionsListing, SessionsPlan, SessionsStatus, SessionsTopicView } from '../../bindings/github.com/quiro90/unicorn/installer'
  import Metric from '../components/Metric.svelte'
  import Icon from '../components/Icon.svelte'
  import Modal from '../components/Modal.svelte'
  import { accelName, engineLabel, originName } from '../lib/llama'

  const PAGE = 25
  const INTERVALS = [5, 15, 30, 60]
  const BUDGETS = [300, 500, 750, 1024, 1536, 2048, 3072]

  let status = $state<SessionsStatus | null>(null)
  let plan = $state<SessionsPlan | null>(null)
  let choice = $state('') // ruta de un llama-server instalado, o '' para descargar la build
  let recommended = $state<string | null>(null) // la opción que propone el plan
  let interval = $state(15)
  let argsText = $state('')
  let project = $state('')
  let filter = $state('')
  let offset = $state(0)
  let listing = $state<SessionsListing | null>(null)
  let topic = $state<SessionsTopicView | null>(null)
  let confirm = $state<{ title: string; text: string; label: string; danger: boolean; action: () => Promise<void> } | null>(null)
  let timer: ReturnType<typeof setInterval> | undefined

  const running = $derived(status?.running != null)
  const enabled = $derived(!!status?.enabled)
  const totals = $derived({
    topics: (status?.projects ?? []).reduce((n, p) => n + p.topics, 0),
    notes: (status?.projects ?? []).reduce((n, p) => n + p.notes, 0),
  })
  // la corrida registra todo proyecto con historiales; se muestran los que tienen temas o están excluidos
  const projects = $derived((status?.projects ?? []).filter((p) => p.topics > 0 || p.excluded))
  const usedPct =$derived(status ? Math.min(100, (100 * status.size_bytes) / (status.budget_mb * 1048576)) : 0)
  const download = $derived.by(() => {
    if (!plan) return 0
    return (choice === '' ? plan.build?.size ?? 0 : 0) + (plan.model.present ? 0 : plan.model.size)
  })

  async function refresh() {
    try {
      status = await ManagerService.SessionsStatus()
      interval = status.interval || 15
      argsText = (status.args ?? []).join(' ')
      if (!status.enabled && !plan) await loadPlan()
    } catch (err) {
      app.say(errorText(err), true)
    }
    if (running && !timer) timer = setInterval(refresh, 3000)
    if (!running && timer) {
      clearInterval(timer)
      timer = undefined
    }
  }
  $effect(() => { refresh() })
  onDestroy(() => clearInterval(timer))

  async function loadPlan() {
    plan = await ManagerService.SessionsPlan()
    // un llama-server al día que ya está instalado se usa; si no, se propone la build
    choice = plan.found?.find((s) => !s.old)?.path ?? ''
    recommended = choice === '' && !plan.build ? null : choice
  }

  async function call(action: () => Promise<unknown>, done?: string) {
    try {
      await action()
      if (done) app.say(done)
    } catch (err) {
      app.say(errorText(err), true)
    }
    await refresh()
  }

  function ask(title: string, text: string, label: string, action: () => Promise<unknown>, danger = true) {
    confirm = { title, text, label, danger, action: async () => { confirm = null; await action() } }
  }

  function enable() {
    const parts = []
    if (choice === '' && plan?.build) parts.push(`llama.cpp ${plan.build.tag} (${plan.build.accel}): ${fmt.mb(plan.build.size)}`)
    if (plan && !plan.model.present) parts.push(`${plan.model.name}: ${fmt.mb(plan.model.size)}`)
    const text = (parts.length
      ? app.t(`Se descarga, con versión fija y verificación sha256: ${parts.join(' · ')}. `, `This downloads, pinned and sha256-verified: ${parts.join(' · ')}. `)
      : '') + app.t('Después se calibra llama-server en tu equipo (unos minutos) y se programa la tarea.', 'Then llama-server is calibrated on your machine (a few minutes) and the task is scheduled.')
    ask(app.t('¿Activar la memoria de sesiones?', 'Turn session memory on?'), text, app.t('Activar', 'Turn on'), async () => {
      if (await app.run(app.t('Activando la memoria de sesiones', 'Turning session memory on'), () => ManagerService.SessionsEnable(choice, interval), true)) {
        plan = null
      }
      await refresh()
    }, false)
  }

  const recalibrate = () => ask(app.t('¿Calibrar de nuevo?', 'Calibrate again?'),
    app.t('Se prueban de nuevo las configuraciones de llama-server y se usan los flags elegidos (reemplazan los personalizados).', 'The llama-server settings are tried again and the chosen flags are used (they replace custom ones).'),
    app.t('Calibrar', 'Calibrate'), async () => { await app.run(app.t('Calibrando llama-server', 'Calibrating llama-server'), () => ManagerService.SessionsRecalibrate(), true); await refresh() }, false)

  // ---- explorar ----

  async function open(root: string) {
    project = root
    filter = ''
    offset = 0
    topic = null
    await load()
  }

  async function load() {
    try {
      listing = await ManagerService.SessionsList(project, filter, offset, PAGE)
    } catch (err) {
      app.say(errorText(err), true)
    }
  }

  async function show(id: number) {
    try {
      topic = await ManagerService.SessionsTopic(id)
    } catch (err) {
      app.say(errorText(err), true)
    }
  }

  let typing: ReturnType<typeof setTimeout> | undefined
  function search(value: string) {
    filter = value
    offset = 0
    clearTimeout(typing)
    typing = setTimeout(load, 200)
  }

  function page(delta: number) {
    offset = Math.max(0, offset + delta * PAGE)
    load()
  }

  async function forget(kind: string, value: string) {
    await call(() => ManagerService.SessionsForget(kind, value))
    if (kind === 'note' && topic) await show(topic.id)
    if (kind === 'topic') topic = null
    if (project) await load()
  }

  function lastRun(): string {
    const r = status?.last_run
    if (!r) return app.t('Todavía no corrió', 'Has not run yet')
    const when = fmt.date(r.finished || r.started)
    if (r.reason) return `${when} · ${r.reason}`
    return `${when} · ${r.blocks} ${app.t('bloques', 'blocks')} · ${r.notes} ${app.t('notas', 'notes')}${r.pending ? ` · ${r.pending} ${app.t('pendientes', 'pending')}` : ''}${r.failed ? ` · ${r.failed} ${app.t('fallidos', 'failed')}` : ''}`
  }
</script>

{#if status?.disabled_now || (!enabled && status?.missing && status?.server)}
  <div class="notice error"><Icon name="info" />{app.t('La memoria de sesiones se desactivó porque falta algo', 'Session memory was turned off because something is missing')}: {status?.missing}. {app.t('Lo guardado sigue intacto: activala de nuevo para volver a descargarlo.', 'What was saved is intact: turn it on again to download it again.')}</div>
{/if}

{#if !enabled}
  <div class="glass card">
    <h2>{app.t('Activar la memoria de sesiones', 'Turn session memory on')}</h2>
    <p>{app.t('Un modelo local (Gemma 4 E4B) lee los historiales de tus agentes en segundo plano y guarda lo que se decidió, propuso o quedó pendiente, por tema. Tu agente lo consulta con unicorn recall. Nada sale de tu equipo; usa memoria y procesador mientras corre, con prioridad baja.', 'A local model (Gemma 4 E4B) reads your agents’ histories in the background and saves what was decided, proposed or left pending, by topic. Your agent looks it up with unicorn recall. Nothing leaves your machine; it uses memory and CPU while it runs, at low priority.')}</p>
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
      <p class="small"><button type="button" class="link" onclick={() => app.go('installed', 'programs')}>{app.t('Gestionar en Instalados', 'Manage in Installed')}</button></p>
      <h3 class="step"><span>2</span>{app.t('Modelo', 'Model')}</h3>
      <p class="mono">{plan.model.name} · {fmt.mb(plan.model.size)} · {plan.model.present ? app.t('ya descargado', 'already downloaded') : app.t('se descarga', 'will be downloaded')}</p>
      <h3 class="step"><span>3</span>{app.t('Frecuencia', 'Frequency')}</h3>
      <div class="listrow">
        <span class="tile-icon"><Icon name="clock" /></span>
        <div class="body"><label for="interval-off"><h3>{app.t('Cada cuánto corre', 'How often it runs')}</h3></label><p>{app.t('Procesa las sesiones que quedaron quietas.', 'It processes sessions that went quiet.')}</p></div>
        <select id="interval-off" class="inline" bind:value={interval}>{#each INTERVALS as m}<option value={m}>{m} min</option>{/each}</select>
      </div>
      <div class="foot">
        {#if download}<small>{app.t('Descarga', 'Download')}: {fmt.mb(download)}</small>{/if}
        <button type="button" class="btn primary" disabled={choice === '' && !plan.build} onclick={enable}><Icon name="download" />{app.t('Activar', 'Turn on')}</button>
      </div>
    {/if}
  </div>
{:else}
  <div class="glass card strip">
    <span class="dot" class:off={!status?.scheduled}></span>
    <div class="body">
      <h3>{app.t('Activa', 'On')} · {status?.engine ? engineLabel(status.engine) : 'llama-server'} · Gemma 4 E4B · {app.t('cada', 'every')} {status?.interval} min</h3>
      <p class="mono small">{status?.engine ? `${status.engine.path} · ${originName(status.engine.origin)}` : status?.server}{status?.scheduled ? '' : ` · ${app.t('la tarea programada no está', 'the scheduled task is missing')}`}</p>
    </div>
    <button type="button" class="btn small" onclick={() => app.go('installed', 'programs')}>{app.t('Cambiar', 'Change')}</button>
    <button type="button" class="btn small" disabled={running} onclick={() => call(() => ManagerService.SessionsDisable(), app.t('Memoria de sesiones desactivada', 'Session memory turned off'))}>{app.t('Desactivar', 'Turn off')}</button>
  </div>

  <div class="grid four" style="margin-top:14px">
    <Metric label={app.t('Temas', 'Topics')} value={fmt.num(totals.topics)} sub={`${fmt.num(status?.projects?.length ?? 0)} ${app.t('proyectos', 'projects')}`} icon="brain" />
    <Metric label={app.t('Notas', 'Notes')} value={fmt.num(totals.notes)} sub={app.t('Una por tema y sesión', 'One per topic and session')} icon="search" />
    <Metric label={app.t('Última corrida', 'Last run')} value={status?.last_run?.status ?? '—'} sub={lastRun()} icon="clock" />
    <Metric label={app.t('Espacio', 'Space')} value={fmt.mb(status?.size_bytes ?? 0)} sub={`${app.t('de', 'of')} ${fmt.num(status?.budget_mb ?? 500)} MB`} icon="database" />
  </div>

  <div class="grid two" style="margin-top:14px">
    <div class="glass card">
      <h2>{app.t('Procesar', 'Process')}</h2>
      <p>{app.t('Corre sola en segundo plano. Se salta con batería baja o poca memoria libre.', 'It runs on its own in the background. It skips on low battery or little free memory.')}</p>
      {#if running}<div class="progress-track"><div class="progress-fill busy"></div></div>{/if}
      <div class="listrow">
        <span class="tile-icon"><Icon name="clock" /></span>
        <div class="body"><label for="interval"><h3>{app.t('Intervalo', 'Interval')}</h3></label></div>
        <select id="interval" class="inline" value={status?.interval} onchange={(e) => call(() => ManagerService.SessionsSetInterval(Number(e.currentTarget.value)))}>
          {#each INTERVALS as m}<option value={m}>{m} min</option>{/each}
        </select>
      </div>
      <div class="foot">
        {#if running}
          <button type="button" class="btn" onclick={() => call(() => ManagerService.SessionsCancel())}><Icon name="close" />{app.t('Cancelar', 'Cancel')}</button>
        {:else}
          <button type="button" class="btn primary" onclick={() => call(() => ManagerService.SessionsRunNow())}><Icon name="spark" />{app.t('Procesar ahora', 'Process now')}</button>
        {/if}
      </div>
    </div>

    <div class="glass card">
      <h2>{app.t('Espacio', 'Space')}</h2>
      <div class="split" role="img" aria-label={app.t('Espacio usado', 'Space used')}><i class="a" style="width:{usedPct}%"></i><i class="b" style="width:{100 - usedPct}%"></i></div>
      <p>{app.t('Al pasar el 90 % del tope se olvidan primero las líneas reemplazadas y después los temas menos usados, hasta bajar al 75 %. Lo decidido o pendiente se conserva más.', 'Past 90% of the limit, replaced lines go first and then the least used topics, until it is back at 75%. What was decided or left pending is kept longer.')}</p>
      <div class="listrow">
        <span class="tile-icon"><Icon name="database" /></span>
        <div class="body"><label for="sbudget"><h3>{app.t('Tope', 'Limit')}</h3></label><p>{app.t('Entre 300 y 3072 MB.', 'Between 300 and 3072 MB.')}</p></div>
        <select id="sbudget" class="inline" value={status?.budget_mb} onchange={(e) => call(() => ManagerService.SessionsSetBudget(Number(e.currentTarget.value)))}>
          {#each BUDGETS as mb}<option value={mb}>{mb} MB</option>{/each}
        </select>
      </div>
      <div class="foot">
        <button type="button" class="btn danger" disabled={running} onclick={() => ask(
          app.t('¿Vaciar la memoria de sesiones?', 'Empty session memory?'),
          app.t('Se borran todos los temas y notas. Sigue activa y vuelve a procesar desde cero.', 'All topics and notes are deleted. It stays on and processes again from scratch.'),
          app.t('Vaciar', 'Empty'), () => forget('all', ''))}><Icon name="trash" />{app.t('Vaciar', 'Empty')}</button>
      </div>
    </div>
  </div>
{/if}

{#if projects.length}
  <div class="glass card" style="margin-top:14px">
    <h2>{app.t('Proyectos', 'Projects')}</h2>
    <div class="list">
      {#each projects as p (p.root)}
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
          <button type="button" class="btn small danger" disabled={running} aria-label={app.t('Borrar proyecto', 'Delete project')} onclick={() => ask(
            app.t('¿Borrar lo de este proyecto?', 'Delete this project’s memory?'), p.root,
            app.t('Borrar', 'Delete'), () => forget('project', p.root))}><Icon name="trash" /></button>
        </div>
      {/each}
    </div>
  </div>
{/if}

{#if project}
  <div class="glass card" style="margin-top:14px">
    <div class="subhead">
      <div><h2>{app.t('Temas', 'Topics')}</h2><p class="mono">{project}</p></div>
      <input class="search" type="search" placeholder={app.t('Buscar por título o tag', 'Search by title or tag')} aria-label={app.t('Buscar por título o tag', 'Search by title or tag')} value={filter} oninput={(e) => search(e.currentTarget.value)} />
    </div>
    {#if listing}
      {#if !listing.topics?.length}<p>{app.t('Ningún tema coincide.', 'No topic matches.')}</p>{/if}
      <div class="list">
        {#each listing.topics ?? [] as t (t.id)}
          <div class="listrow">
            <div class="body">
              <h3>{t.title}</h3>
              <p>{t.updated} · {t.notes} {app.t('notas', 'notes')}{t.tags?.length ? ` · ${t.tags.join(', ')}` : ''}</p>
            </div>
            <button type="button" class="btn small" onclick={() => show(t.id)}>{app.t('Abrir', 'Open')}</button>
            <button type="button" class="btn small danger" disabled={running} aria-label={app.t('Borrar tema', 'Delete topic')} onclick={() => ask(
              app.t('¿Borrar este tema?', 'Delete this topic?'), t.title, app.t('Borrar', 'Delete'), () => forget('topic', String(t.id)))}><Icon name="trash" /></button>
          </div>
        {/each}
      </div>
      <div class="foot">
        <small>{listing.total ? offset + 1 : 0}–{Math.min(offset + PAGE, listing.total)} {app.t('de', 'of')} {fmt.num(listing.total)}</small>
        <button type="button" class="btn small" disabled={offset === 0} onclick={() => page(-1)}>{app.t('Anterior', 'Previous')}</button>
        <button type="button" class="btn small" disabled={offset + PAGE >= listing.total} onclick={() => page(1)}>{app.t('Siguiente', 'Next')}</button>
      </div>
    {/if}
  </div>
{/if}

{#if enabled}
  <details class="glass card" style="margin-top:14px">
    <summary><h2>{app.t('Avanzado', 'Advanced')}</h2></summary>
    <p>{app.t('Flags de llama-server. Los calibrados son los de por defecto; podés cambiarlos y volver a ellos. El llama-server se cambia en Instalados.', 'llama-server flags. The calibrated ones are the default; you can change them and go back to them. The llama-server is changed in Installed.')}</p>
    <label for="args"><h3>{app.t('Flags', 'Flags')}</h3></label>
    <div class="row">
      <input id="args" class="mono grow" bind:value={argsText} />
      <button type="button" class="btn small" disabled={argsText === (status?.args ?? []).join(' ')} onclick={() => call(() => ManagerService.SessionsSetArgs(argsText), app.t('Guardado', 'Saved'))}>{app.t('Guardar', 'Save')}</button>
    </div>
    <p class="mono small">{app.t('Calibrado', 'Calibrated')}: {(status?.calibrated ?? []).join(' ') || '—'}</p>
    {#each status?.trials ?? [] as t}
      <p class="small"><span class="mono">{(t.args ?? []).join(' ')}</span> · {t.ok ? `${app.t('lee', 'reads')} ${Math.round(t.read ?? 0)} t/s · ${app.t('escribe', 'writes')} ${(t.write ?? 0).toFixed(1)} t/s` : t.error}</p>
    {/each}
    <div class="foot">
      <button type="button" class="btn" disabled={!status?.calibrated?.length} onclick={() => call(() => ManagerService.SessionsResetArgs(), app.t('Flags calibrados', 'Calibrated flags'))}>{app.t('Volver a lo calibrado', 'Back to calibrated')}</button>
      <button type="button" class="btn" disabled={running} onclick={recalibrate}><Icon name="refresh" />{app.t('Calibrar de nuevo', 'Calibrate again')}</button>
    </div>
  </details>
{/if}

{#if topic}
  {@const view = topic}
  <Modal title={view.title} wide onclose={() => (topic = null)}>
    {#if view.tags?.length}<p class="small">{view.tags.join(' · ')}</p>{/if}
    {#each view.notes ?? [] as n (n.id)}
      <div class="note">
        <div class="note-head">
          <small>{n.at} · {n.agent} · <span class="mono">{n.session}</span></small>
          <button type="button" class="btn small danger" disabled={running} aria-label={app.t('Borrar nota', 'Delete note')} onclick={() => forget('note', String(n.id))}><Icon name="close" /></button>
        </div>
        <ul>{#each n.lines ?? [] as l}<li class:replaced={l.replaced}>{l.text}</li>{/each}</ul>
        {#if n.unverified?.length}<p class="small warn">{app.t('Sin respaldo en la conversación', 'Not backed by the conversation')}: {n.unverified.join(', ')}</p>{/if}
      </div>
    {/each}
    {#snippet actions()}<button type="button" class="btn" onclick={() => (topic = null)}>{app.t('Cerrar', 'Close')}</button>{/snippet}
  </Modal>
{/if}

{#if confirm}
  {@const c = confirm}
  <Modal title={c.title} onclose={() => (confirm = null)}>
    <p>{c.text}</p>
    {#snippet actions()}
      <button type="button" class="btn" onclick={() => (confirm = null)}>{app.t('Cancelar', 'Cancel')}</button>
      <button type="button" class="btn" class:danger={c.danger} class:primary={!c.danger} onclick={c.action}>{c.label}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .choice { cursor: pointer }
  .choice .tag { margin-left: 6px }
  .step { display: flex; align-items: center; gap: 8px; margin-top: 14px }
  .step span { display: inline-grid; place-items: center; width: 20px; height: 20px; border-radius: 50%; background: #d9f5eb; color: #0b5144; font-size: 11px }
  :global(.dark) .step span { background: #1f4a40; color: #c7ede1 }
  .link { background: none; border: 0; padding: 0; color: inherit; text-decoration: underline; cursor: pointer; font: inherit }
  .strip { display: flex; align-items: center; gap: 12px }
  .strip .body { flex: 1; min-width: 0 }
  .strip .dot { width: 10px; height: 10px; border-radius: 50%; background: #2fb589; flex: none }
  .strip .dot.off { background: #d99a2b }
  .row { display: flex; gap: 8px; align-items: center; margin-bottom: 8px }
  .grow { flex: 1; min-width: 0; padding: 8px 10px; border-radius: 10px; border: 1px solid var(--line); background: transparent; color: inherit }
  .small { font-size: 11px; word-break: break-all }
  .warn { color: #a15c00 }
  .foot small { margin-right: auto; color: var(--muted) }
  details summary { cursor: pointer; list-style: none }
  details summary h2 { display: inline }
  .note { border-top: 1px solid var(--line); padding: 10px 0 }
  .note-head { display: flex; align-items: center; justify-content: space-between; gap: 8px }
  .note-head small { color: var(--muted) }
  .note ul { margin: 6px 0 0 18px; padding: 0 }
  .note li { margin: 3px 0 }
  .replaced { text-decoration: line-through; color: var(--muted) }
</style>
