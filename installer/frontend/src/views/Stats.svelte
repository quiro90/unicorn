<script lang="ts">
  // Lo que unicorn anota en stats.json (solo lectura). Lo que todavía no registra (por día,
  // por agente) queda en gris.
  import { app, fmt } from '../lib/app.svelte'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { Stats } from '../../bindings/github.com/quiro90/unicorn/installer'
  import Heading from './Heading.svelte'
  import Metric from '../components/Metric.svelte'
  import Icon from '../components/Icon.svelte'

  let stats = $state<Stats | null>(null)
  const refresh = () => ManagerService.Stats().then((s) => (stats = s))
  $effect(() => { refresh() })

  const total = $derived(stats?.total)
  const peak = $derived(Math.max(1, ...(total?.latency ?? [0])))
  const delivered = $derived(total ? total.tokensOut + total.tokensAvoided : 0)
  const savedPct = $derived(delivered ? Math.round((100 * (total?.tokensAvoided ?? 0)) / delivered) : 0)

  // bucket es la etiqueta corta del rango i: su límite superior ("200ms", "2s"), o "+30s" el último.
  function bucket(i: number): string {
    const b = stats?.bucketsMs ?? []
    const short = (ms: number) => (ms >= 1000 ? `${ms / 1000}s` : `${ms}ms`)
    return i < b.length ? short(b[i]) : `+${short(b[b.length - 1] ?? 0)}`
  }
</script>

<Heading eyebrow={app.t('Actividad local', 'Local activity')} title={app.t('Estadísticas', 'Statistics')}
  text={app.t('Lo que Unicorn anota en tu equipo, sin telemetría: solo números por proyecto.', 'What Unicorn records on your machine, no telemetry: only numbers per project.')}>
  {#snippet action()}<button type="button" class="btn" onclick={refresh}><Icon name="refresh" />{app.t('Actualizar', 'Refresh')}</button>{/snippet}
</Heading>

{#if stats && !stats.available}
  <div class="glass empty">
    <div class="tile-icon"><Icon name="chart" /></div>
    <h2>{stats.reason === 'missing' ? app.t('Todavía no hay estadísticas', 'No statistics yet') : app.t('No se pudieron leer las estadísticas', 'Statistics could not be read')}</h2>
    <p>{stats.reason === 'missing'
      ? app.t('Se llenan solas cuando tu agente usa unicorn.', 'They fill up on their own when your agent uses unicorn.')
      : app.t('stats.json tiene un formato que este Manager no conoce. Actualizá el Manager o usá unicorn stats en la terminal.', 'stats.json has a format this Manager does not know. Update the Manager or use unicorn stats in the terminal.')}</p>
  </div>
{:else if stats && total}
  <div class="grid four">
    <Metric label={app.t('Consultas', 'Queries')} value={fmt.num(total.queries)} sub={`${fmt.num(total.searches)} ${app.t('búsquedas', 'searches')} · ${app.t('desde', 'since')} ${fmt.date(total.since)}`} icon="search" />
    <Metric label={app.t('Tiempo medio', 'Average time')} value={fmt.ms(total.avgMs)} sub={app.t('Por consulta', 'Per query')} icon="clock" />
    <Metric label={app.t('Tokens evitados', 'Tokens avoided')} value={fmt.num(total.tokensAvoided)} sub={`${savedPct}% ${app.t('de lo que habría leído', 'of what it would have read')}`} icon="coins" />
    <Metric label={app.t('Caché', 'Cache')} value={`${total.cacheHitPct}%`} sub={app.t('Aciertos de embeddings', 'Embedding hits')} icon="database" />
  </div>

  <div class="grid two" style="margin-top:14px">
    <div class="glass chart">
      <div class="chart-head"><div><h2>{app.t('Latencia', 'Latency')}</h2><small>{app.t('Consultas por rango de tiempo', 'Queries per time range')}</small></div></div>
      <div class="bars" role="img" aria-label={app.t('Histograma de latencia', 'Latency histogram')}>
        {#each total.latency as n, i (i)}
          {#if n > 0 || i < 10}
            <div class="barcol" title={`${bucket(i)}: ${n}`}><div class="bar" style="height:{(n / peak) * 100}%"></div><small>{bucket(i)}</small></div>
          {/if}
        {/each}
      </div>
    </div>
    <div class="glass card">
      <h2>{app.t('Tokens', 'Tokens')}</h2>
      <small>{app.t('Entregados al agente frente a evitados', 'Delivered to the agent versus avoided')}</small>
      <div class="split" role="img" aria-label={`${savedPct}%`}>
        <i class="a" style="width:{savedPct}%"></i><i class="b" style="width:{100 - savedPct}%"></i>
      </div>
      <div class="list">
        <div class="listrow"><div class="body"><h3>{app.t('Evitados', 'Avoided')}</h3></div><b>{fmt.num(total.tokensAvoided)}</b></div>
        <div class="listrow"><div class="body"><h3>{app.t('Entregados', 'Delivered')}</h3></div><b>{fmt.num(total.tokensOut)}</b></div>
        <div class="listrow"><div class="body"><h3>{app.t('Archivos', 'Files')}</h3></div><b>{fmt.num(total.files)}</b></div>
        <div class="listrow"><div class="body"><h3>{app.t('Indexaciones', 'Index runs')}</h3></div><b>{fmt.num(total.indexRuns)}</b></div>
      </div>
    </div>
  </div>

  <div class="section-title"><h2>{app.t('Por proyecto', 'By project')}</h2></div>
  <div class="glass card">
    <table>
      <thead><tr>
        <th>{app.t('Proyecto', 'Project')}</th><th class="num">{app.t('Consultas', 'Queries')}</th><th class="num">{app.t('Tiempo medio', 'Avg time')}</th>
        <th class="num">{app.t('Tokens evitados', 'Tokens avoided')}</th><th class="num">{app.t('Caché', 'Cache')}</th><th class="num">{app.t('Última', 'Last')}</th>
      </tr></thead>
      <tbody>
        {#each stats.projects as p (p.path)}
          <tr><td class="mono">{p.path}</td><td class="num">{fmt.num(p.queries)}</td><td class="num">{fmt.ms(p.avgMs)}</td>
            <td class="num">{fmt.num(p.tokensAvoided)}</td><td class="num">{p.cacheHitPct}%</td><td class="num">{fmt.date(p.last)}</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}

<div class="grid two" style="margin-top:14px">
  <div class="glass card soon-box" aria-disabled="true">
    <div class="chart-head"><h2>{app.t('Actividad por día', 'Daily activity')}</h2><span class="soon-tag">{app.t('Próximamente', 'Soon')}</span></div>
    <p>{app.t('Unicorn todavía no guarda el historial por día.', 'Unicorn does not keep a daily history yet.')}</p>
  </div>
  <div class="glass card soon-box" aria-disabled="true">
    <div class="chart-head"><h2>{app.t('Actividad por agente', 'Activity by agent')}</h2><span class="soon-tag">{app.t('Próximamente', 'Soon')}</span></div>
    <p>{app.t('Unicorn todavía no distingue qué agente hizo cada consulta.', 'Unicorn does not tell which agent made each query yet.')}</p>
  </div>
</div>
