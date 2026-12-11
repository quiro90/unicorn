<script lang="ts">
  // Lo que unicorn anota en stats.json (solo lectura). El total y cada proyecto traen las
  // mismas cifras, así que el filtro por proyecto solo elige cuál mostrar.
  import { app, fmt } from '../lib/app.svelte'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { Stats } from '../../bindings/github.com/quiro90/unicorn/installer'
  import Heading from './Heading.svelte'
  import Metric from '../components/Metric.svelte'
  import Icon from '../components/Icon.svelte'
  import ProjectPicker from '../components/ProjectPicker.svelte'

  let stats = $state<Stats | null>(null)
  // '' es Todos; si no, la ruta del proyecto elegido
  let selected = $state('')
  const refresh = () => ManagerService.Stats().then((s) => (stats = s))
  // unicorn escribe stats.json en cada llamada: con la página abierta se relee sola cada 15 s
  $effect(() => {
    refresh()
    const timer = setInterval(refresh, 15_000)
    return () => clearInterval(timer)
  })

  const view = $derived(stats?.projects?.find((p) => p.path === selected) ?? stats?.total)
  const paths = $derived((stats?.projects ?? []).map((p) => p.path))
  const peak = $derived(Math.max(1, ...(view?.latency ?? [0])))

  // Nombres de los tipos de llamada (stats/usage.rs `Kind`).
  const KINDS: Record<string, [string, string]> = {
    search: ['Búsqueda', 'Search'],
    list: ['Listado', 'List'],
    read: ['Lectura', 'Read'],
    document: ['Documento', 'Document'],
    web: ['Web', 'Web'],
    other: ['Otros', 'Other'],
    hook: ['Salidas de la IA', 'AI outputs'],
  }
  const kindName = (kind: string) => app.t(...(KINDS[kind] ?? [kind, kind]))

  // bucket es la etiqueta corta del rango i: su límite superior ("200ms", "2s"), o "+30s" el último.
  function bucket(i: number): string {
    const b = stats?.bucketsMs ?? []
    const short = (ms: number) => (ms >= 1000 ? `${ms / 1000}s` : `${ms}ms`)
    return i < b.length ? short(b[i]) : `+${short(b[b.length - 1] ?? 0)}`
  }
</script>

<Heading eyebrow={app.t('Actividad local', 'Local activity')} title={app.t('Estadísticas', 'Statistics')}
  text={app.t('Lo que Unicorn anota en tu equipo, sin telemetría: solo números por proyecto.', 'What Unicorn records on your machine, no telemetry: only numbers per project.')}>
  {#snippet action()}
    <button type="button" class="btn" onclick={refresh}><Icon name="refresh" />{app.t('Recargar datos', 'Reload data')}</button>
  {/snippet}
</Heading>

<!-- en su propia fila y a todo el ancho: una ruta larga no empuja la cabecera fuera de la pantalla -->
{#if stats?.available}
  <div class="filter">
    <ProjectPicker bind:value={selected} projects={paths} allLabel={app.t('Todos los proyectos', 'All projects')} label={app.t('Proyecto', 'Project')} />
  </div>
{/if}

{#if stats && !stats.available}
  <div class="glass empty">
    <div class="tile-icon"><Icon name="chart" /></div>
    <h2>{stats.reason === 'missing' ? app.t('Todavía no hay estadísticas', 'No statistics yet') : app.t('No se pudieron leer las estadísticas', 'Statistics could not be read')}</h2>
    <p>{stats.reason === 'missing'
      ? app.t('Se llenan solas cuando tu agente usa unicorn.', 'They fill up on their own when your agent uses unicorn.')
      : app.t('stats.json tiene un formato que este Manager no conoce. Actualizá el Manager o usá unicorn stats en la terminal.', 'stats.json has a format this Manager does not know. Update the Manager or use unicorn stats in the terminal.')}</p>
  </div>
{:else if stats && view}
  <div class="grid four">
    <Metric label={app.t('Consultas', 'Queries')} value={fmt.num(view.queries)} sub={`${fmt.num(view.searches)} ${app.t('búsquedas', 'searches')} · ${app.t('desde', 'since')} ${fmt.date(view.since)}`} icon="search" />
    <Metric label={app.t('Tiempo medio', 'Average time')} value={fmt.ms(view.avgMs)} sub={app.t('Por consulta', 'Per query')} icon="clock" />
    <Metric label={app.t('Tokens ahorrados', 'Tokens saved')} value={fmt.num(view.tokensSaved)} sub={`${view.savedPct}% ${app.t('de lo que habría recibido', 'of what it would have received')}`} icon="coins" />
    <Metric label={app.t('Caché', 'Cache')} value={`${view.cacheHitPct}%`} sub={app.t('Aciertos de embeddings', 'Embedding hits')} icon="database" />
  </div>

  <div class="grid two">
    <div class="glass chart">
      <div class="chart-head"><div><h2>{app.t('Latencia', 'Latency')}</h2><small>{app.t('Consultas por rango de tiempo', 'Queries per time range')}</small></div></div>
      <div class="bars" role="img" aria-label={app.t('Histograma de latencia', 'Latency histogram')}>
        {#each view.latency as n, i (i)}
          {#if n > 0 || i < 10}
            <div class="barcol" title={`${bucket(i)}: ${n}`}><div class="bar" style="height:{(n / peak) * 100}%"></div><small>{bucket(i)}</small></div>
          {/if}
        {/each}
      </div>
    </div>
    <div class="glass card">
      <h2>{app.t('Tokens', 'Tokens')}</h2>
      <small>{app.t('Ahorrados frente a lo que habría recibido sin Unicorn (aproximado)', 'Saved versus what it would have received without Unicorn (approximate)')}</small>
      <div class="split" role="img" aria-label={`${view.savedPct}%`}>
        <i class="a" style="width:{view.savedPct}%"></i><i class="b" style="width:{100 - view.savedPct}%"></i>
      </div>
      <div class="list">
        <div class="listrow"><div class="body"><h3>{app.t('Ahorrados', 'Saved')}</h3></div><b>{fmt.num(view.tokensSaved)}</b></div>
        <div class="listrow"><div class="body"><h3>{app.t('Entregados', 'Delivered')}</h3><p>{app.t('Al responder consultas', 'Answering queries')}</p></div><b>{fmt.num(view.tokensOut)}</b></div>
        <div class="listrow"><div class="body"><h3>{app.t('Archivos', 'Files')}</h3></div><b>{fmt.num(view.files)}</b></div>
        <div class="listrow"><div class="body"><h3>{app.t('Indexaciones', 'Index runs')}</h3></div><b>{fmt.num(view.indexRuns)}</b></div>
      </div>
    </div>
  </div>

  <div class="section-title"><h2>{app.t('Por tipo', 'By kind')}</h2></div>
  <div class="glass card">
    <table>
      <thead><tr>
        <th>{app.t('Tipo', 'Kind')}</th><th class="num">{app.t('Llamadas', 'Calls')}</th><th class="num">{app.t('Sin Unicorn', 'Without Unicorn')}</th>
        <th class="num">{app.t('Entregados', 'Delivered')}</th><th class="num">{app.t('Ahorrados', 'Saved')}</th><th class="num">%</th>
      </tr></thead>
      <tbody>
        {#each view.kinds as k (k.kind)}
          <tr><td>{kindName(k.kind)}</td><td class="num">{fmt.num(k.calls)}</td><td class="num">{fmt.num(k.raw)}</td>
            <td class="num">{fmt.num(k.out)}</td><td class="num">{fmt.num(k.saved)}</td><td class="num">{k.savedPct}%</td></tr>
        {:else}
          <tr><td colspan="6">{app.t('Sin llamadas todavía', 'No calls yet')}</td></tr>
        {/each}
      </tbody>
    </table>
  </div>

  <div class="section-title"><h2>{app.t('Por proyecto', 'By project')}</h2></div>
  <div class="glass card">
    <table>
      <thead><tr>
        <th>{app.t('Proyecto', 'Project')}</th><th class="num">{app.t('Consultas', 'Queries')}</th><th class="num">{app.t('Tiempo medio', 'Avg time')}</th>
        <th class="num">{app.t('Tokens ahorrados', 'Tokens saved')}</th><th class="num">{app.t('Caché', 'Cache')}</th><th class="num">{app.t('Última', 'Last')}</th>
      </tr></thead>
      <tbody>
        {#each stats.projects as p (p.path)}
          <tr class:current={p.path === selected}>
            <td class="mono"><button type="button" class="mutedlink mono" onclick={() => (selected = p.path === selected ? '' : p.path)}>{p.path}</button></td>
            <td class="num">{fmt.num(p.queries)}</td><td class="num">{fmt.ms(p.avgMs)}</td>
            <td class="num">{fmt.num(p.tokensSaved)} · {p.savedPct}%</td><td class="num">{p.cacheHitPct}%</td><td class="num">{fmt.date(p.last)}</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}

<style>
  .filter { margin: -8px 0 22px }
  tr.current td { background: #d9f5eb60 }
</style>
