<script lang="ts">
  // Memorias: la de archivos (siempre activa: se explora, se controla y se vacía, no se apaga)
  // y la de sesiones (en diseño). Todo pasa por `unicorn memory …`; acá no se abre la base.
  import { onDestroy } from 'svelte'
  import { app, errorText, fmt } from '../lib/app.svelte'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { MemoryListing, MemoryStatus } from '../../bindings/github.com/quiro90/unicorn/installer'
  import Heading from './Heading.svelte'
  import Metric from '../components/Metric.svelte'
  import Icon from '../components/Icon.svelte'
  import Modal from '../components/Modal.svelte'

  const PAGE = 25
  const BUDGETS = [300, 400, 500, 600, 700, 800, 900, 1024]

  let tab = $state<'files' | 'sessions'>('files')
  let status = $state<MemoryStatus | null>(null)
  let project = $state('')
  let filter = $state('')
  let offset = $state(0)
  let listing = $state<MemoryListing | null>(null)
  let confirm = $state<{ title: string; text: string; label: string; action: () => Promise<void> } | null>(null)
  let timer: ReturnType<typeof setInterval> | undefined

  const running = $derived(status?.running != null)
  const progress = $derived(status?.progress ?? null)
  const totals = $derived({
    projects: status?.projects?.length ?? 0,
    files: (status?.projects ?? []).reduce((n, p) => n + p.files, 0),
    pairs: (status?.projects ?? []).reduce((n, p) => n + p.pairs, 0),
  })
  const lastExplored = $derived(Math.max(0, ...(status?.projects ?? []).map((p) => p.explored_at)))
  const usedPct = $derived(status ? Math.min(100, (100 * status.size_bytes) / (status.budget_mb * 1048576)) : 0)

  async function refresh() {
    try {
      status = await ManagerService.MemoryStatus()
    } catch (err) {
      app.say(errorText(err), true)
    }
    // mientras explora, se mira el avance cada segundo; al terminar se deja de mirar
    if (running && !timer) timer = setInterval(refresh, 1000)
    if (!running && timer) {
      clearInterval(timer)
      timer = undefined
      if (project) await load()
    }
  }
  $effect(() => { refresh() })
  onDestroy(() => clearInterval(timer))

  async function call(action: () => Promise<unknown>) {
    try {
      await action()
    } catch (err) {
      app.say(errorText(err), true)
    }
    await refresh()
  }

  const explore = () => call(() => ManagerService.MemoryExplore())
  const cancel = () => call(() => ManagerService.MemoryCancel())
  const setBudget = (mb: number) => call(() => ManagerService.SetMemoryBudget(mb))

  function ask(title: string, text: string, label: string, action: () => Promise<unknown>) {
    confirm = { title, text, label, action: async () => { confirm = null; await call(action); if (project) await load() } }
  }

  // ---- Controlar ----

  async function open(root: string) {
    project = root
    filter = ''
    offset = 0
    await load()
  }

  async function load() {
    try {
      listing = await ManagerService.MemoryList(project, filter, offset, PAGE)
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

  function phaseName(phase: string): string {
    const names: Record<string, [string, string]> = {
      agents: ['Leyendo historiales de los agentes', 'Reading agent histories'],
      projects: ['Agrupando proyectos', 'Grouping projects'],
      git: ['Leyendo Git', 'Reading Git'],
      cleanup: ['Limpiando archivos que ya no existen', 'Cleaning up files that no longer exist'],
      saving: ['Guardando', 'Saving'],
      done: ['Exploración terminada', 'Exploration finished'],
      failed: ['La exploración falló', 'The exploration failed'],
    }
    const [es, en] = names[phase] ?? [phase, phase]
    return app.t(es, en)
  }

  // lo que vino de Git, del uso real o de ambos
  function origin(git: number, used: number): string {
    if (git > 0 && used > 0) return app.t('Git y uso', 'Git and use')
    return used > 0 ? app.t('uso', 'use') : 'Git'
  }
</script>

<Heading eyebrow={app.t('Memoria local', 'Local memory')} title={app.t('Memorias', 'Memories')}
  text={app.t('Lo que Unicorn recuerda en tu equipo para que el agente no vuelva a buscar lo que ya encontró.', 'What Unicorn remembers on your machine so the agent does not search again for what it already found.')}>
  {#snippet action()}<button type="button" class="btn" onclick={refresh}><Icon name="refresh" />{app.t('Actualizar', 'Refresh')}</button>{/snippet}
</Heading>

<div class="tabs" role="tablist">
  <button type="button" role="tab" aria-selected={tab === 'files'} class:active={tab === 'files'} onclick={() => (tab = 'files')}>
    <Icon name="folder" />{app.t('Relaciones de archivos', 'File relations')}
  </button>
  <button type="button" role="tab" aria-selected={tab === 'sessions'} class:active={tab === 'sessions'} onclick={() => (tab = 'sessions')}>
    <Icon name="brain" />{app.t('Sesiones', 'Sessions')}<span class="tag neutral">{app.t('En diseño', 'In design')}</span>
  </button>
</div>

{#if tab === 'sessions'}
  <div class="glass empty soon-box" aria-disabled="true">
    <div class="tile-icon"><Icon name="brain" /></div>
    <h2>{app.t('Memoria de sesiones', 'Session memory')}</h2>
    <p>{app.t('Objetivos, propuestas y decisiones de sesiones anteriores, compartidos entre agentes. Todavía no existe: será opcional.', 'Goals, proposals and decisions from earlier sessions, shared between agents. It does not exist yet: it will be optional.')}</p>
    <span class="tag neutral">{app.t('No disponible todavía', 'Not available yet')}</span>
  </div>
{:else}
  <div class="grid four">
    <Metric label={app.t('Proyectos', 'Projects')} value={fmt.num(totals.projects)} sub={`${app.t('Última exploración', 'Last exploration')}: ${fmt.date(lastExplored)}`} icon="folder" />
    <Metric label={app.t('Archivos', 'Files')} value={fmt.num(totals.files)} sub={app.t('Con alguna relación', 'With some relation')} icon="search" />
    <Metric label={app.t('Relaciones', 'Relations')} value={fmt.num(totals.pairs)} sub={app.t('De Git y del uso real', 'From Git and real use')} icon="link" />
    <Metric label={app.t('Espacio', 'Space')} value={fmt.mb(status?.size_bytes ?? 0)} sub={`${app.t('de', 'of')} ${fmt.num(status?.budget_mb ?? 300)} MB`} icon="database" />
  </div>

  <div class="grid two" style="margin-top:14px">
    <div class="glass card">
      <h2>{app.t('Explorar relaciones', 'Explore relations')}</h2>
      <p>{app.t('Lee los historiales de tus agentes y Git para aprender qué archivos se usan juntos, y borra los que ya no existen. Corre aparte y con prioridad baja: podés seguir usando el Manager y tus agentes.', 'Reads your agents’ histories and Git to learn which files are used together, and removes the ones that no longer exist. It runs on its own at low priority: you can keep using the Manager and your agents.')}</p>
      {#if running && progress}
        <div class="progress-track"><div class="progress-fill" class:busy={!progress.total} style="width:{progress.total ? (100 * progress.done) / progress.total : 0}%"></div></div>
        <p><b>{phaseName(progress.phase)}</b>{progress.total ? ` · ${progress.done} / ${progress.total}` : ''}</p>
        {#if progress.current}<p class="mono small">{progress.current}</p>{/if}
      {:else if progress?.phase === 'failed'}
        <div class="notice error"><Icon name="info" />{progress.error}</div>
      {:else if progress && progress.phase !== 'done'}
        <div class="notice"><Icon name="info" />{app.t('La última exploración se cortó. Lo guardado quedó bien; al explorar de nuevo, sigue desde ahí.', 'The last exploration was cut short. What was saved is fine; exploring again continues from there.')}</div>
      {/if}
      {#each progress?.notes ?? [] as note}<div class="notice"><Icon name="info" />{note}</div>{/each}
      <div class="foot">
        {#if running}
          <button type="button" class="btn" onclick={cancel}><Icon name="close" />{app.t('Cancelar', 'Cancel')}</button>
        {:else}
          <button type="button" class="btn primary" onclick={explore}><Icon name="search" />{app.t('Explorar relaciones', 'Explore relations')}</button>
        {/if}
      </div>
    </div>

    <div class="glass card">
      <h2>{app.t('Espacio', 'Space')}</h2>
      <div class="split" role="img" aria-label={app.t('Espacio usado', 'Space used')}><i class="a" style="width:{usedPct}%"></i><i class="b" style="width:{100 - usedPct}%"></i></div>
      <p>{app.t('Siempre activa. Al pasar el 90 % del tope se olvidan las relaciones menos usadas hasta bajar al 75 %.', 'Always on. Past 90% of the limit, the least used relations are forgotten until it is back at 75%.')}</p>
      <div class="listrow">
        <span class="tile-icon"><Icon name="database" /></span>
        <div class="body"><label for="budget"><h3>{app.t('Tope', 'Limit')}</h3></label><p>{app.t('Entre 300 y 1024 MB.', 'Between 300 and 1024 MB.')}</p></div>
        <select id="budget" class="inline" value={status?.budget_mb ?? 300} disabled={running} onchange={(e) => setBudget(Number(e.currentTarget.value))}>
          {#each BUDGETS as mb}<option value={mb}>{mb} MB</option>{/each}
        </select>
      </div>
      <div class="foot">
        <button type="button" class="btn danger" disabled={running} onclick={() => ask(
          app.t('¿Vaciar la memoria?', 'Empty the memory?'),
          app.t('Se borran todas las relaciones de todos los proyectos. La memoria sigue activa y vuelve a aprender desde cero.', 'All relations of every project are deleted. The memory stays on and learns again from scratch.'),
          app.t('Vaciar memoria', 'Empty memory'), () => ManagerService.MemoryForgetAll())}>
          <Icon name="trash" />{app.t('Vaciar memoria', 'Empty memory')}
        </button>
      </div>
    </div>
  </div>

  <div class="glass card" style="margin-top:14px">
    <h2>{app.t('Proyectos', 'Projects')}</h2>
    {#if !status?.projects?.length}
      <p>{app.t('Todavía no hay nada. Explorá relaciones, o se va llenando solo cuando tu agente usa unicorn.', 'Nothing yet. Explore relations, or it fills up on its own when your agent uses unicorn.')}</p>
    {/if}
    <div class="list">
      {#each status?.projects ?? [] as p (p.root)}
        <div class="listrow">
          <span class="tile-icon"><Icon name="folder" /></span>
          <div class="body">
            <h3 class="mono">{p.root}</h3>
            <p>{p.excluded ? app.t('Excluido: no aprende', 'Excluded: does not learn') : `${fmt.num(p.files)} ${app.t('archivos', 'files')} · ${fmt.num(p.pairs)} ${app.t('relaciones', 'relations')} · ${fmt.date(p.explored_at)}`}</p>
          </div>
          {#if !p.excluded}<button type="button" class="btn small" onclick={() => open(p.root)}><Icon name="search" />{app.t('Controlar', 'Review')}</button>{/if}
          <button type="button" class="btn small" disabled={running} onclick={() => call(() => ManagerService.MemoryExclude(p.root, !p.excluded))}>
            {p.excluded ? app.t('Incluir', 'Include') : app.t('Excluir', 'Exclude')}
          </button>
          <button type="button" class="btn small danger" disabled={running} aria-label={app.t('Borrar proyecto', 'Delete project')} onclick={() => ask(
            app.t('¿Borrar este proyecto?', 'Delete this project?'), p.root,
            app.t('Borrar', 'Delete'), () => ManagerService.MemoryForgetProject(p.root))}><Icon name="trash" /></button>
        </div>
      {/each}
    </div>
  </div>

  {#if project}
    <div class="glass card" style="margin-top:14px">
      <div class="subhead">
        <div><h2>{app.t('Controlar', 'Review')}</h2><p class="mono">{project}</p></div>
        <input class="search" type="search" placeholder={app.t('Buscar por ruta', 'Search by path')} aria-label={app.t('Buscar por ruta', 'Search by path')} value={filter} oninput={(e) => search(e.currentTarget.value)} />
      </div>
      {#if listing}
        {#if !listing.files?.length}<p>{app.t('Ningún archivo coincide.', 'No file matches.')}</p>{/if}
        <div class="list">
          {#each listing.files ?? [] as f (f.path)}
            <div class="listrow file">
              <div class="body">
                <h3 class="mono">{f.path}</h3>
                {#each f.relations ?? [] as r (r.path)}
                  <div class="relation">
                    <span class="mono">↔ {r.path}</span>
                    <span class="tag neutral">{origin(r.git, r.used)}</span>
                    <small>{r.score.toFixed(1)} · {r.seen}×{r.last_use ? ` · ${fmt.date(r.last_use)}` : ''}</small>
                    <button type="button" class="btn small danger" disabled={running} aria-label={app.t('Borrar relación', 'Delete relation')}
                      onclick={() => call(async () => { await ManagerService.MemoryForgetPair(project, f.path, r.path); await load() })}><Icon name="close" /></button>
                  </div>
                {/each}
              </div>
              <button type="button" class="btn small danger" disabled={running} aria-label={app.t('Borrar archivo y sus relaciones', 'Delete file and its relations')}
                onclick={() => ask(app.t('¿Borrar este archivo de la memoria?', 'Delete this file from memory?'),
                  app.t(`Se borran ${f.path} y todas sus relaciones. Puede volver a aprenderse con uso o commits nuevos.`, `${f.path} and all its relations are deleted. It can be learned again from new use or commits.`),
                  app.t('Borrar', 'Delete'), () => ManagerService.MemoryForgetFile(project, f.path))}><Icon name="trash" /></button>
            </div>
          {/each}
        </div>
        <div class="foot">
          <small>{offset + 1}–{Math.min(offset + PAGE, listing.total)} {app.t('de', 'of')} {fmt.num(listing.total)}</small>
          <button type="button" class="btn small" disabled={offset === 0} onclick={() => page(-1)}>{app.t('Anterior', 'Previous')}</button>
          <button type="button" class="btn small" disabled={offset + PAGE >= listing.total} onclick={() => page(1)}>{app.t('Siguiente', 'Next')}</button>
        </div>
      {/if}
    </div>
  {/if}
{/if}

{#if confirm}
  {@const c = confirm}
  <Modal title={c.title} onclose={() => (confirm = null)}>
    <p>{c.text}</p>
    {#snippet actions()}
      <button type="button" class="btn" onclick={() => (confirm = null)}>{app.t('Cancelar', 'Cancel')}</button>
      <button type="button" class="btn danger" onclick={c.action}><Icon name="trash" />{c.label}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .tabs { display: flex; gap: 8px; margin-bottom: 14px }
  .tabs button { display: inline-flex; align-items: center; gap: 8px; padding: 9px 14px; border-radius: 11px; border: 1px solid var(--line); background: #ffffff70; font-weight: 650; font-size: 13px }
  .tabs button :global(svg) { width: 16px; height: 16px }
  .tabs button.active { background: #d9f5eb; border-color: #bce9db; color: #0b5144 }
  :global(.dark) .tabs button { background: #ffffff10 }
  :global(.dark) .tabs button.active { background: #1f4a40; color: #c7ede1 }
  .file { align-items: flex-start }
  .relation { display: flex; align-items: center; gap: 8px; margin-top: 6px; flex-wrap: wrap }
  .relation small { color: var(--muted) }
  .small { font-size: 11px; word-break: break-all }
  .foot small { margin-right: auto; color: var(--muted) }
</style>
