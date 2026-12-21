<script lang="ts">
  import { onMount } from 'svelte'
  import { app, fmt } from '../lib/app.svelte'
  import { Carousel } from '../lib/carousel.svelte'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { Diagnostics, Stats } from '../../bindings/github.com/quiro90/unicorn/installer'
  import runnerPet from '../../../../assets/unicorn.pet.runner.png'
  import Icon from '../components/Icon.svelte'
  import Logo from '../components/Logo.svelte'
  import Metric from '../components/Metric.svelte'

  const carousel = new Carousel(2, 5000)

  let stats = $state<Stats | null>(null)
  let diag = $state<Diagnostics | null>(null)
  $effect(() => {
    ManagerService.Stats().then((s) => (stats = s))
    ManagerService.Diagnostics().then((d) => (diag = d))
  })
  onMount(() => {
    const mq = typeof window !== 'undefined' && typeof window.matchMedia === 'function'
      ? window.matchMedia('(prefers-reduced-motion: reduce)')
      : null
    carousel.start(mq?.matches ?? false)
    const onMotion = (e: MediaQueryListEvent) => carousel.setReducedMotion(e.matches)
    mq?.addEventListener('change', onMotion)
    return () => {
      mq?.removeEventListener('change', onMotion)
      carousel.stop()
    }
  })
  const total = $derived(stats?.available ? stats.total : null)
  const agents = $derived(app.state?.clients?.filter((c) => c.selected).length ?? 0)
  const modelsOk = $derived((diag?.models ?? []).every((m) => m.present))
</script>

<section class="hero-carousel" aria-roledescription="carousel"
  aria-label={app.t('Destacados de Unicorn', 'Unicorn highlights')}
  onmouseenter={() => carousel.setHover(true)}
  onmouseleave={() => carousel.setHover(false)}
  onfocusin={() => carousel.setFocus(true)}
  onfocusout={(e) => {
    if (!e.currentTarget.contains(e.relatedTarget as Node | null)) carousel.setFocus(false)
  }}>
  <div class="glass hero-stage">
    <div class="hero hero-slide" class:active={carousel.index === 0}
      aria-hidden={carousel.index !== 0} inert={carousel.index !== 0}>
      <div class="hero-copy">
        <div class="eyebrow">{app.t('Tu espacio de trabajo', 'Your workspace')}</div>
        <h1>{app.t('Un pequeño toque de magia.', 'A small touch of magic.')}</h1>
        <p>{app.t('Todo lo que tu unicornio necesita, en un solo lugar. Administrá tus agentes y el motor local.', 'Everything your unicorn needs, in one place. Manage your agents and the local engine.')}</p>
        <button type="button" class="btn primary" onclick={() => (app.page = 'agents')}>{app.t('Gestionar agentes', 'Manage agents')}<Icon name="arrow" /></button>
      </div>
      <div class="hero-art"><i class="orbit"></i><i class="orbit o2"></i><Logo /></div>
    </div>

    <div class="hero hero-slide hero-reverse" class:active={carousel.index === 1}
      aria-hidden={carousel.index !== 1} inert={carousel.index !== 1}>
      <div class="hero-art"><i class="orbit"></i><i class="orbit o2"></i><img class="unicorn-logo" src={runnerPet} alt="Unicorn Hub" /></div>
      <div class="hero-copy">
        <div class="eyebrow">{app.t('Gestioná memoria y conexión web', 'Manage memory and web access')}</div>
        <h1>{app.t('Dale memoria y contexto online eficiente.', 'Give your agents efficient online memory and context.')}</h1>
        <p>{app.t('Creá tu cuenta gratis en la plataforma y disfrutá la magia, con total respeto por tu privacidad.', 'Create your free account on the platform and enjoy the magic, with full respect for your privacy.')}</p>
        <button type="button" class="btn primary" onclick={app.openHub}>{app.t('Conectar MCP', 'Connect MCP')}<Icon name="external" /></button>
      </div>
    </div>
  </div>

  <div class="hero-dots" role="group" aria-label={app.t('Cambiar cartel', 'Switch highlight')}>
    <button type="button" class="hero-dot" class:active={carousel.index === 0}
      aria-pressed={carousel.index === 0}
      aria-label={app.t('Ver espacio de trabajo local', 'Show local workspace highlight')}
      onclick={() => carousel.select(0)}><i></i></button>
    <button type="button" class="hero-dot" class:active={carousel.index === 1}
      aria-pressed={carousel.index === 1}
      aria-label={app.t('Ver Unicorn Hub y conexión MCP', 'Show Unicorn Hub and MCP highlight')}
      onclick={() => carousel.select(1)}><i></i></button>
  </div>
</section>

<div class="section-title"><h2>{app.t('Un vistazo', 'At a glance')}</h2>
  {#if !total}<span class="tag neutral">{app.t('Sin estadísticas todavía', 'No statistics yet')}</span>{/if}</div>
<div class="grid">
  <Metric label={app.t('Consultas', 'Queries')} value={total ? fmt.num(total.queries) : '—'} sub={app.t('Todos los proyectos', 'All projects')} icon="search" />
  <Metric label={app.t('Tiempo medio', 'Average time')} value={total ? fmt.ms(total.avgMs) : '—'} sub={app.t('Por consulta', 'Per query')} icon="clock" />
  <Metric label={app.t('Agentes', 'Agents')} value={String(agents)} sub={app.t('Integraciones instaladas', 'Installed integrations')} icon="bot" />
</div>

<div class="grid {total ? 'two' : 'one'}">
  {#if total}
    <div class="glass card">
      <h2>{app.t('Uso', 'Usage')}</h2>
      <small>{app.t('Tokens ahorrados frente a lo que habría recibido el agente', 'Tokens saved versus what the agent would have received')}</small>
      <div class="split" role="img" aria-label={`${total.savedPct}%`}><i class="a" style="width:{total.savedPct}%"></i><i class="b" style="width:{100 - total.savedPct}%"></i></div>
      <p>{total.savedPct}% {app.t('ahorrado', 'saved')} · {fmt.num(total.queries)} {app.t('consultas', 'queries')} · {fmt.ms(total.avgMs)} {app.t('de media', 'average')} · {total.cacheHitPct}% {app.t('de caché', 'cache')}</p>
      <div class="foot"><button type="button" class="btn small" onclick={() => app.go('stats')}>{app.t('Ver estadísticas', 'See statistics')}<Icon name="arrow" /></button></div>
    </div>
  {/if}
  <div class="glass card">
    <h2>{app.t('Estado de instalación', 'Installation status')}</h2>
    <div class="list">
      <button type="button" class="listrow button" onclick={() => (app.page = 'settings')}>
        <span class="tile-icon"><Icon name="terminal" /></span>
        <div class="body"><h3>Unicorn CLI</h3><p>{diag?.version || app.t('Sin respuesta del binario', 'No answer from the binary')} · <span class="mono">{app.state?.bin}</span></p></div><Icon name="chevron" />
      </button>
      <button type="button" class="listrow button" onclick={() => app.requestPage('advanced', 'models')}>
        <span class="tile-icon"><Icon name="database" /></span>
        <div class="body"><h3>{app.t('Modelos Blink', 'Blink models')}</h3><p>{modelsOk ? app.t('Código y multilingüe, descargados', 'Code and multilingual, downloaded') : app.t('Falta descargar o reparar', 'Need download or repair')}</p></div><Icon name="chevron" />
      </button>
    </div>
  </div>
</div>

<div class="section-title"><h2>{app.t('Acceso rápido', 'Quick access')}</h2></div>
<div class="glass card list">
  <button type="button" class="listrow button" onclick={() => (app.page = 'memory')}>
    <span class="tile-icon"><Icon name="brain" /></span>
    <div class="body"><h3>{app.t('Relación de archivos', 'File relations')}</h3><p>{app.t('Qué archivos se usan juntos, aprendido de Git y del uso.', 'Which files are used together, learned from Git and use.')}</p></div><Icon name="chevron" />
  </button>
</div>
