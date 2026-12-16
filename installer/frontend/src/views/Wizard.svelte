<script lang="ts">
  // Asistente de primera instalación: Bienvenida → Agentes → Servicios API → Confirmar →
  // Instalación. Alt+← / Alt+→ cambian de paso; Enter avanza si el foco no está en un control.
  import { app, fmt, type Lang } from '../lib/app.svelte'
  import { chosenProfiles } from '../lib/selection'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { IconName } from '../lib/icons'
  import Icon from '../components/Icon.svelte'
  import Toggle from '../components/Toggle.svelte'
  import Logo from '../components/Logo.svelte'
  import Note from '../components/Note.svelte'
  import AgentCards from '../components/AgentCards.svelte'
  import ProviderRows from '../components/ProviderRows.svelte'
  import OperationLog from '../components/OperationLog.svelte'
  import NextSteps from '../components/NextSteps.svelte'
  import OpenManagerButton from '../components/OpenManagerButton.svelte'
  import { keepNext } from '../lib/actions'

  // una instalación que se cortó abre en Confirmar con lo que ya quedó elegido
  let step = $state(app.state?.partial ? 3 : 0)
  let panel: HTMLElement | undefined = $state()
  const steps = $derived([
    app.t('Bienvenida', 'Welcome'), app.t('Agentes', 'Agents'), app.t('Servicios API', 'API services'),
    app.t('Confirmar', 'Confirm'), app.t('Instalación', 'Installation'),
  ])
  const installing = $derived(step === 4)
  const done = $derived(installing && app.op !== null && !app.op.running && !app.op.error)
  const manual = $derived(done && (app.op?.next ?? []).some((n) => n.kind === 'manual'))

  function go(to: number) {
    if (to < 0 || to > 3 || installing) return
    step = to
    queueMicrotask(() => panel?.querySelector<HTMLElement>('h1, h2')?.focus())
  }

  async function install() {
    if (installing) return
    step = 4
    const ok = await app.run(app.t('Instalando Unicorn', 'Installing Unicorn'), async () => keepNext(await ManagerService.Install(app.request())))
    if (ok) app.draft.keys.clear()
    queueMicrotask(() => panel?.querySelector<HTMLElement>('h2')?.focus())
  }

  // retry vuelve a instalar con lo mismo: lo ya escrito y verificado no se repite
  function retry() {
    app.op = null
    step = 3
    void install()
  }

  function review() {
    app.op = null
    step = 3
    queueMicrotask(() => panel?.querySelector<HTMLElement>('h2')?.focus())
  }

  function keydown(e: KeyboardEvent) {
    if (document.querySelector('.modal-bg')) return
    if (e.altKey && e.key === 'ArrowRight') { go(step + 1); e.preventDefault() }
    if (e.altKey && e.key === 'ArrowLeft') { go(step - 1); e.preventDefault() }
    const target = e.target as HTMLElement
    if (e.key === 'Enter' && !e.altKey && !target.closest('button, input, select, textarea, a')) {
      if (step < 3) go(step + 1)
      else if (step === 3) install()
      else if (done) void app.openInstalled()
      e.preventDefault()
    }
  }

  const summary = $derived.by((): [IconName, string, string][] => {
    const s = app.state
    const d = app.draft
    if (!s) return []
    const profiles = chosenProfiles(d)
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
      <div class="field language">
        <label for="lang">{app.t('Idioma de Unicorn', 'Unicorn language')}</label>
        <select id="lang" value={app.lang} onchange={(e) => app.setLang(e.currentTarget.value as Lang)}>
          <option value="es">Español</option><option value="en">English</option>
        </select>
      </div>
      <button type="button" class="btn primary" onclick={() => go(1)}>{app.t('Comenzar instalación', 'Start installation')}<Icon name="arrow" /></button>
      <small class="keys"><kbd>Enter</kbd> {app.t('avanza', 'next')} · <kbd>Alt</kbd>+<kbd>←</kbd>/<kbd>→</kbd> {app.t('cambia de paso', 'change step')}</small>
    </section>
  {:else if step === 1}
    <section class="glass wizard-panel">
      <h2 tabindex="-1">{app.t('Conectá tus agentes', 'Connect your agents')}</h2>
      <p>{app.t('Todos reciben la skill; los que lo permiten, también un hook (unicorn va delante solo). Vienen marcados los que tienen su carpeta en tu usuario.', 'All get the skill; those that allow it also get a hook (unicorn goes in front on its own). The ones with a folder in your user come checked.')}</p>
      <AgentCards />
    </section>
  {:else if step === 2}
    <section class="stack">
      <div class="glass wizard-panel">
        <h2 tabindex="-1">{app.t('Conectá servicios web', 'Connect web services')}</h2>
        <p>{app.t('Podés omitir este paso: Unicorn ya busca en la web sin claves. El uso gratuito y la disponibilidad dependen de cada proveedor.', 'You can skip this step: Unicorn already searches the web without keys. Free use and availability depend on each provider.')}</p>
      </div>
      <ProviderRows />
    </section>
  {:else if step === 3}
    <section class="glass wizard-panel">
      <h2 tabindex="-1">{app.state?.partial ? app.t('Terminá la instalación', 'Finish the installation') : app.t('Todo listo para instalar', 'Ready to install')}</h2>
      {#if app.state?.partial}
        <Note>{app.t('La instalación anterior no terminó. Instalar la retoma con lo que ya quedó guardado; lo descargado y verificado no se vuelve a bajar.', 'The previous installation did not finish. Install resumes it with what was already saved; what was downloaded and verified is not downloaded again.')}</Note>
      {:else}
        <p>{app.t('Revisá la configuración antes de continuar.', 'Review the configuration before continuing.')}</p>
      {/if}
      <div class="list">
        {#each summary as [icon, h, p] (h)}
          <div class="listrow"><span class="tile-icon"><Icon name={icon} /></span><div class="body"><h3>{h}</h3><p>{p}</p></div></div>
        {/each}
        <div class="listrow">
          <span class="tile-icon"><Icon name="terminal" /></span>
          <div class="body"><h3>{app.t('PATH del usuario', 'User PATH')}</h3><p>{app.t('unicorn y unicorn-manager quedan disponibles desde una terminal nueva; los hooks lo necesitan.', 'unicorn and unicorn-manager are available from a new terminal; hooks need it.')}</p></div>
        </div>
        {@render shortcutRow('menu', app.t('Acceso en el menú', 'Menu shortcut'), app.t('En el menú del sistema, al Manager que queda en', 'In the system menu, to the Manager kept in'))}
        {@render shortcutRow('desktop', app.t('Acceso en el Escritorio', 'Desktop shortcut'), app.t('En el Escritorio, al Manager que queda en', 'On the Desktop, to the Manager kept in'))}
      </div>
    </section>
  {:else}
    <section class="glass wizard-panel">
      <div class="eyebrow">{done ? app.t('Instalación completa', 'Installation complete') : app.op?.error ? app.t('Instalación', 'Installation') : app.t('Instalando', 'Installing')}</div>
      <h2 tabindex="-1">{manual ? app.t('Instalado: falta un paso en un agente', 'Installed: one agent needs a step')
        : done ? app.t('¡Tu unicornio está listo!', 'Your unicorn is ready!')
        : app.op?.error ? app.t('La instalación se interrumpió', 'Installation interrupted')
        : app.t('Preparando tu unicornio…', 'Preparing your unicorn…')}</h2>
      <OperationLog>
        {#if app.op?.error}<p>{app.t('Lo que ya quedó (claves, agentes, modelos verificados) se conserva: Reintentar sigue desde ahí, también si cerrás y volvés a abrir el Manager.', 'What is already done (keys, agents, verified models) is kept: Retry continues from there, also if you close and reopen the Manager.')}</p>{/if}
        {#if app.openError}<div class="notice error" role="alert">{app.openError}</div>{/if}
        {#if done}
          <Note>{app.t('Abrí una terminal nueva para usar unicorn. Este Manager quedó en', 'Open a new terminal to use unicorn. This Manager is now in')} <span class="mono">{app.state?.bin}</span></Note>
          <NextSteps steps={app.op?.next ?? []} />
        {/if}
      </OperationLog>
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
      <OpenManagerButton />
    {:else if installing && app.op?.error}
      <div class="actions">
        <button type="button" class="btn" onclick={review}><Icon name="back" />{app.t('Volver al resumen', 'Back to summary')}</button>
        <button type="button" class="btn primary" onclick={retry}><Icon name="refresh" />{app.t('Reintentar', 'Retry')}</button>
      </div>
    {/if}
  </div>
</div>

{#snippet shortcutRow(key: 'menu' | 'desktop', title: string, text: string)}
  <div class="listrow">
    <span class="tile-icon"><Icon name="link" /></span>
    <div class="body"><h3>{title}</h3><p>{text} <span class="mono">{app.state?.bin}</span>.</p></div>
    <div class="shortcut"><Toggle on={app.draft.shortcuts[key]} label={title} onchange={(on) => (app.draft.shortcuts[key] = on)} /></div>
  </div>
{/snippet}

<style>
  .language { min-width: 220px }
  .keys { margin-top: 14px }
  .actions { display: flex; gap: 10px }
  .shortcut { display: flex; align-items: center; flex: none }
</style>
