<script lang="ts">
  import { app, fmt } from '../lib/app.svelte'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { Diagnostics, Stats } from '../../bindings/github.com/quiro90/unicorn/installer'
  import Icon from '../components/Icon.svelte'
  import Logo from '../components/Logo.svelte'
  import Metric from '../components/Metric.svelte'
  import Toggle from '../components/Toggle.svelte'
  import { setPath, setShortcut } from '../lib/actions'

  let stats = $state<Stats | null>(null)
  let diag = $state<Diagnostics | null>(null)
  $effect(() => {
    ManagerService.Stats().then((s) => (stats = s))
    ManagerService.Diagnostics().then((d) => (diag = d))
  })
  const total = $derived(stats?.available ? stats.total : null)
  const agents = $derived(app.state?.clients?.filter((c) => c.selected).length ?? 0)
  const services = $derived(app.state?.providers?.filter((p) => p.configured).length ?? 0)
  const modelsOk = $derived((diag?.models ?? []).every((m) => m.present))
</script>

<section class="glass hero">
  <div>
    <div class="eyebrow">{app.t('Tu espacio de trabajo', 'Your workspace')}</div>
    <h1>{app.t('Un pequeño toque de magia.', 'A small touch of magic.')}</h1>
    <p>{app.t('Todo lo que tu unicornio necesita, en un solo lugar. Administrá tus agentes, servicios y el motor local.', 'Everything your unicorn needs, in one place. Manage your agents, services and the local engine.')}</p>
    <button type="button" class="btn primary" onclick={() => (app.page = 'agents')}>{app.t('Gestionar agentes', 'Manage agents')}<Icon name="arrow" /></button>
  </div>
  <div class="hero-art"><i class="orbit"></i><i class="orbit o2"></i><Logo /></div>
</section>

<div class="section-title"><h2>{app.t('Un vistazo', 'At a glance')}</h2>
  {#if !total}<span class="tag neutral">{app.t('Sin estadísticas todavía', 'No statistics yet')}</span>{/if}</div>
<div class="grid four">
  <Metric label={app.t('Consultas', 'Queries')} value={total ? fmt.num(total.queries) : '—'} sub={app.t('Todos los proyectos', 'All projects')} icon="search" />
  <Metric label={app.t('Tiempo medio', 'Average time')} value={total ? fmt.ms(total.avgMs) : '—'} sub={app.t('Por consulta', 'Per query')} icon="clock" />
  <Metric label={app.t('Agentes', 'Agents')} value={String(agents)} sub={app.t('Integraciones instaladas', 'Installed integrations')} icon="bot" />
  <Metric label={app.t('Servicios API', 'API services')} value={String(services)} sub={app.t('Claves configuradas', 'Configured keys')} icon="key" />
</div>

<div class="grid two" style="margin-top:14px">
  <div class="glass chart soon-box" aria-disabled="true">
    <div class="chart-head"><div><h2>{app.t('Actividad por día', 'Daily activity')}</h2><small>{app.t('Unicorn todavía no guarda el historial por día.', 'Unicorn does not keep a daily history yet.')}</small></div><span class="soon-tag">{app.t('Próximamente', 'Soon')}</span></div>
    <div class="bars">{#each [30, 55, 40, 70, 50, 82, 64] as v, i (i)}<div class="barcol"><div class="bar" style="height:{v}%"></div></div>{/each}</div>
  </div>
  <div class="glass card">
    <h2>{app.t('Estado de instalación', 'Installation status')}</h2>
    <div class="list">
      <button type="button" class="listrow button" onclick={() => (app.page = 'settings')}>
        <span class="tile-icon"><Icon name="terminal" /></span>
        <div class="body"><h3>Unicorn CLI</h3><p>{diag?.version || app.t('Sin respuesta del binario', 'No answer from the binary')} · <span class="mono">{app.state?.bin}</span></p></div><Icon name="chevron" />
      </button>
      <button type="button" class="listrow button" onclick={() => (app.page = 'models')}>
        <span class="tile-icon"><Icon name="database" /></span>
        <div class="body"><h3>{app.t('Modelos Blink', 'Blink models')}</h3><p>{modelsOk ? app.t('Código y multilingüe, descargados', 'Code and multilingual, downloaded') : app.t('Falta descargar o reparar', 'Need download or repair')}</p></div><Icon name="chevron" />
      </button>
      <button type="button" class="listrow button" onclick={() => (app.page = 'api')}>
        <span class="tile-icon"><Icon name="globe" /></span>
        <div class="body"><h3>{app.t('Búsqueda web', 'Web search')}</h3><p>{app.t('Búsqueda integrada sin clave', 'Built-in search, no key')}{services ? ` · ${services} ${app.t('servicios', 'services')}` : ''}</p></div><Icon name="chevron" />
      </button>
    </div>
  </div>
</div>

<div class="section-title"><h2>{app.t('Acceso rápido', 'Quick access')}</h2></div>
<div class="glass card list">
  <div class="listrow">
    <span class="tile-icon"><Icon name="terminal" /></span>
    <div class="body"><h3>{app.t('PATH del usuario', 'User PATH')}</h3><p>{app.t('Usar unicorn desde una terminal nueva.', 'Use unicorn from a new terminal.')}</p></div>
    <Toggle on={app.state?.onPath ?? false} label={app.t('PATH del usuario', 'User PATH')} onchange={setPath} />
  </div>
  <div class="listrow">
    <span class="tile-icon"><Icon name="link" /></span>
    <div class="body"><h3>{app.t('Acceso directo al Manager', 'Manager shortcut')}</h3><p>{app.t('En el menú del sistema.', 'In the system menu.')}</p></div>
    <Toggle on={app.state?.shortcut ?? false} label={app.t('Acceso directo', 'Shortcut')} onchange={setShortcut} />
  </div>
  <button type="button" class="listrow button" onclick={() => (app.page = 'memory')}>
    <span class="tile-icon"><Icon name="brain" /></span>
    <div class="body"><h3>{app.t('Memorias', 'Memories')}</h3><p>{app.t('Relaciones de archivos y notas de sesiones.', 'File relations and session notes.')}</p></div><Icon name="chevron" />
  </button>
</div>
