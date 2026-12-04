<script lang="ts">
  // Asistente de primera instalación: Bienvenida → Agentes → Servicios API → Confirmar →
  // Instalación. Alt+← / Alt+→ cambian de paso; Enter avanza si el foco no está en un control.
  import { app, fmt, type Lang } from '../lib/app.svelte'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { IconName } from '../lib/icons'
  import Icon from '../components/Icon.svelte'
  import Logo from '../components/Logo.svelte'
  import Toggle from '../components/Toggle.svelte'
  import Note from '../components/Note.svelte'
  import AgentCards from '../components/AgentCards.svelte'
  import ProviderRows from '../components/ProviderRows.svelte'
  import OperationLog from '../components/OperationLog.svelte'

  let step = $state(0)
  let panel: HTMLElement | undefined = $state()
  const steps = $derived([
    app.t('Bienvenida', 'Welcome'), app.t('Agentes', 'Agents'), app.t('Servicios API', 'API services'),
    app.t('Confirmar', 'Confirm'), app.t('Instalación', 'Installation'),
  ])
  const installing = $derived(step === 4)
  const done = $derived(installing && app.op !== null && !app.op.running && !app.op.error)

  function go(to: number) {
    if (to < 0 || to > 3 || installing) return
    step = to
    queueMicrotask(() => panel?.querySelector<HTMLElement>('h1, h2')?.focus())
  }

  async function install() {
    step = 4
    await app.run(app.t('Instalando Unicorn', 'Installing Unicorn'), () => ManagerService.Apply(app.request()))
  }

  async function finish() {
    app.op = null
    await app.load()
    app.page = 'home'
    app.setup = false
  }

  function keydown(e: KeyboardEvent) {
    if (document.querySelector('.modal-bg')) return
    if (e.altKey && e.key === 'ArrowRight') { go(step + 1); e.preventDefault() }
    if (e.altKey && e.key === 'ArrowLeft') { go(step - 1); e.preventDefault() }
    const target = e.target as HTMLElement
    if (e.key === 'Enter' && !e.altKey && !target.closest('button, input, select, textarea, a')) {
      if (step < 3) go(step + 1)
      else if (step === 3) install()
      else if (done) finish()
      e.preventDefault()
    }
  }

  const summary = $derived.by((): [IconName, string, string][] => {
    const s = app.state
    const d = app.draft
    if (!s) return []
    const profiles = [...(d.clients.has('Claude Code') ? d.claude : []), ...(d.clients.has('Codex') ? d.codex : [])]
    const chosen = (s.providers ?? []).filter((p) => d.providers.has(p.name)).map((p) => p.label)
    return [
      ['folder', app.t('Destino', 'Destination'), s.home],
      ['bot', app.t('Agentes', 'Agents'), [...d.clients].join(', ') || app.t('Ninguno', 'None')],
      ['settings', app.t('Perfiles', 'Profiles'), profiles.join(', ') || app.t('Ninguno', 'None')],
      ['database', app.t('Modelos Blink', 'Blink models'), app.t(`código y multilingüe · hasta ${fmt.mb(s.modelBytes)} desde huggingface.co`, `code and multilingual · up to ${fmt.mb(s.modelBytes)} from huggingface.co`)],
      ['key', app.t('Servicios opcionales', 'Optional services'), chosen.join(', ') || app.t('Ninguno', 'None')],
      ['globe', app.t('Búsqueda web', 'Web search'), (s.freeEngines ?? []).join(' · ')],
    ]
  })
</script>

<svelte:window onkeydown={keydown} />

<div class="wizard" bind:this={panel}>
  <ol class="steps" aria-label={app.t('Pasos', 'Steps')}>
    {#each steps as s, i (i)}
      <li class="step" class:current={i === step} class:done={i < step} aria-current={i === step ? 'step' : undefined}><i></i>{s}</li>
    {/each}
  </ol>

  {#if step === 0}
    <section class="glass intro">
      <div class="hero-art"><i class="orbit"></i><i class="orbit o2"></i><Logo /></div>
      <div class="eyebrow">{app.t('Bienvenido a Unicorn', 'Welcome to Unicorn')}</div>
      <h1 tabindex="-1">{app.t('Más contexto.', 'More context.')}<br />{app.t('Un poco de magia.', 'A little magic.')}</h1>
      <p>{app.t(
        'Unicorn ayuda a tu agente de IA a gastar menos tokens: usa las herramientas de siempre (rg, grep, cat, curl, búsqueda web…) con unicorn delante y recibe solo lo relevante. Este asistente lo instala y lo conecta con tus agentes.',
        'Unicorn helps your AI agent spend fewer tokens: it runs the usual tools (rg, grep, cat, curl, web search…) with unicorn in front and gets only what matters. This wizard installs it and connects it to your agents.')}</p>
      <div class="facts">
        <span><Icon name="shield" />{app.t('Instalación por usuario', 'Per-user install')}</span>
        <span><Icon name="database" />{app.t('Modelos locales', 'Local models')}</span>
        <span><Icon name="bot" />{app.t('Integraciones de agentes', 'Agent integrations')}</span>
      </div>
      <div class="field" style="min-width:220px">
        <label for="lang">{app.t('Idioma de Unicorn', 'Unicorn language')}</label>
        <select id="lang" value={app.lang} onchange={(e) => app.setLang(e.currentTarget.value as Lang)}>
          <option value="es">Español</option><option value="en">English</option>
        </select>
      </div>
      <button type="button" class="btn primary" onclick={() => go(1)}>{app.t('Comenzar instalación', 'Start installation')}<Icon name="arrow" /></button>
      <small style="margin-top:14px"><kbd>Enter</kbd> {app.t('avanza', 'next')} · <kbd>Alt</kbd>+<kbd>←</kbd>/<kbd>→</kbd> {app.t('cambia de paso', 'change step')}</small>
    </section>
  {:else if step === 1}
    <section class="glass wizard-panel">
      <h2 tabindex="-1">{app.t('Conectá tus agentes', 'Connect your agents')}</h2>
      <p>{app.t('Todos reciben la skill; los que lo permiten, también un hook (unicorn va delante solo). Vienen marcados los que tienen su carpeta en tu usuario.', 'All get the skill; those that allow it also get a hook (unicorn goes in front on its own). The ones with a folder in your user come checked.')}</p>
      <AgentCards />
    </section>
  {:else if step === 2}
    <section class="wizard-panel" style="padding:0">
      <div class="glass wizard-panel" style="margin-bottom:14px">
        <h2 tabindex="-1">{app.t('Conectá servicios web', 'Connect web services')}</h2>
        <p style="margin:0">{app.t('Podés omitir este paso: Unicorn ya busca en la web sin claves. El uso gratuito y la disponibilidad dependen de cada proveedor.', 'You can skip this step: Unicorn already searches the web without keys. Free use and availability depend on each provider.')}</p>
      </div>
      <ProviderRows />
    </section>
  {:else if step === 3}
    <section class="glass wizard-panel">
      <h2 tabindex="-1">{app.t('Todo listo para instalar', 'Ready to install')}</h2>
      <p>{app.t('Revisá la configuración antes de continuar.', 'Review the configuration before continuing.')}</p>
      <div class="list">
        {#each summary as [icon, h, p] (h)}
          <div class="listrow"><span class="tile-icon"><Icon name={icon} /></span><div class="body"><h3>{h}</h3><p>{p}</p></div></div>
        {/each}
        <div class="listrow">
          <span class="tile-icon"><Icon name="terminal" /></span>
          <div class="body"><h3>{app.t('Añadir al PATH del usuario', 'Add to the user PATH')}</h3><p>{app.t('Para usar unicorn desde una terminal nueva; los hooks lo necesitan si la ruta tiene espacios.', 'To use unicorn from a new terminal; hooks need it if the path has spaces.')}</p></div>
          <Toggle on={app.draft.addPath} label={app.t('Añadir al PATH', 'Add to PATH')} onchange={(on) => (app.draft.addPath = on)} />
        </div>
        <div class="listrow">
          <span class="tile-icon"><Icon name="link" /></span>
          <div class="body"><h3>{app.t('Crear acceso directo', 'Create shortcut')}</h3><p>{app.t('Al Manager que queda en', 'To the Manager kept in')} <span class="mono">{app.state?.bin}</span></p></div>
          <Toggle on={app.draft.shortcut} label={app.t('Crear acceso directo', 'Create shortcut')} onchange={(on) => (app.draft.shortcut = on)} />
        </div>
      </div>
    </section>
  {:else}
    <section class="glass wizard-panel">
      <div class="eyebrow">{done ? app.t('Instalación completa', 'Installation complete') : app.op?.error ? app.t('Algo falló', 'Something failed') : app.t('Instalando', 'Installing')}</div>
      <h2 tabindex="-1">{done ? app.t('¡Tu unicornio está listo!', 'Your unicorn is ready!') : app.t('Preparando tu unicornio…', 'Preparing your unicorn…')}</h2>
      <OperationLog />
      {#if done}<Note>{app.t('Abrí una terminal nueva para usar unicorn. Este Manager quedó en', 'Open a new terminal to use unicorn. This Manager is now in')} <span class="mono">{app.state?.bin}</span></Note>{/if}
    </section>
  {/if}

  <div class="foot">
    {#if step > 0 && !installing}
      <button type="button" class="btn" onclick={() => go(step - 1)}><Icon name="back" />{app.t('Atrás', 'Back')}</button>
    {:else}<span></span>{/if}
    {#if step === 1 || step === 2}
      <button type="button" class="btn primary" onclick={() => go(step + 1)}>{step === 2 && app.draft.providers.size === 0 ? app.t('Omitir', 'Skip') : app.t('Siguiente', 'Next')}<Icon name="arrow" /></button>
    {:else if step === 3}
      <button type="button" class="btn primary" onclick={install}><Icon name="download" />{app.t('Instalar', 'Install')}</button>
    {:else if installing && done}
      <button type="button" class="btn primary" onclick={finish}>{app.t('Abrir administrador', 'Open manager')}<Icon name="arrow" /></button>
    {:else if installing && app.op?.error}
      <button type="button" class="btn primary" onclick={() => { app.op = null; step = 3 }}><Icon name="back" />{app.t('Volver a intentar', 'Try again')}</button>
    {/if}
  </div>
</div>
