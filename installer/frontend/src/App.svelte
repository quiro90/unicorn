<script lang="ts">
  // Sin instalación: el asistente. Con instalación: el administrador. Ctrl+1…8 cambia de
  // sección; Esc cierra el diálogo abierto (Modal.svelte).
  import { onMount } from 'svelte'
  import { app, pages } from './lib/app.svelte'
  import Sidebar from './components/Sidebar.svelte'
  import TitleBar from './components/TitleBar.svelte'
  import OperationModal from './components/OperationModal.svelte'
  import OperationToast from './components/OperationToast.svelte'
  import Icon from './components/Icon.svelte'
  import Logo from './components/Logo.svelte'
  import Wizard from './views/Wizard.svelte'
  import Home from './views/Home.svelte'
  import Agents from './views/Agents.svelte'
  import Api from './views/Api.svelte'
  import Stats from './views/Stats.svelte'
  import Memory from './views/Memory.svelte'
  import Installed from './views/Installed.svelte'
  import Settings from './views/Settings.svelte'
  import Advanced from './views/Advanced.svelte'

  let loadError = $state('')
  const views = { home: Home, agents: Agents, api: Api, stats: Stats, memory: Memory, installed: Installed, settings: Settings, advanced: Advanced }
  const labels: Record<string, [string, string]> = {
    home: ['Resumen', 'Overview'], agents: ['Agentes', 'Agents'], api: ['Servicios API', 'API services'], stats: ['Estadísticas', 'Statistics'],
    memory: ['Memorias', 'Memories'], installed: ['Instalados', 'Installed'], settings: ['Configuración', 'Settings'], advanced: ['Avanzado', 'Advanced'],
  }
  const View = $derived(views[app.page])

  onMount(() => {
    app.listen()
    app.load().then(() => (app.setup = !app.state?.installed)).catch((err) => (loadError = String(err)))
  })

  $effect(() => {
    document.body.classList.toggle('dark', app.dark)
    document.documentElement.lang = app.lang
  })

  function keydown(e: KeyboardEvent) {
    if (app.setup || !e.ctrlKey || document.querySelector('.modal-bg')) return
    const n = Number(e.key)
    if (n >= 1 && n <= pages.length) {
      app.page = pages[n - 1]
      e.preventDefault()
    }
  }
</script>

<svelte:window onkeydown={keydown} />

{#if app.uninstalled}
  <div class="app solo">
    <main class="main"><div class="inner">
      <TitleBar label={app.t('Desinstalado', 'Uninstalled')} />
      <section class="glass intro">
        <div class="hero-art"><Logo /></div>
        <h1>{app.t('Unicorn se desinstaló.', 'Unicorn was uninstalled.')}</h1>
        <p>{app.t('Cerrá el Manager para terminar de borrar su carpeta.', 'Close the Manager to finish removing its folder.')}</p>
        <button type="button" class="btn primary" onclick={app.close}><Icon name="close" />{app.t('Cerrar', 'Close')}</button>
      </section>
    </div></main>
  </div>
{:else if !app.state}
  <div class="app solo"><main class="main"><div class="inner">
    <TitleBar label="…" />
    {#if loadError}<div class="notice error">{loadError}</div>{/if}
  </div></main></div>
{:else if app.setup}
  <div class="app solo">
    <main class="main"><div class="inner"><TitleBar label={app.t('Instalación', 'Installation')} /><Wizard /></div></main>
  </div>
{:else}
  <div class="app">
    <Sidebar />
    <main class="main"><div class="inner">
      <TitleBar label={app.t(...labels[app.page])} />
      {#key app.page}<View />{/key}
    </div></main>
  </div>
  <OperationModal />
  <OperationToast />
{/if}

{#if app.toast}<div class="toast" class:error={app.toast.error} role="status">{app.toast.text}</div>{/if}
