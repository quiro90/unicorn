<script lang="ts">
  // Sin instalación: el asistente. Con instalación: el administrador. Ctrl+1…8 cambia de
  // sección; Esc cierra el diálogo abierto (Modal.svelte).
  import { onMount } from 'svelte'
  import { app, pages } from './lib/app.svelte'
  import Sidebar from './components/Sidebar.svelte'
  import TitleBar from './components/TitleBar.svelte'
  import OperationModal from './components/OperationModal.svelte'
  import UnsavedDialog from './components/UnsavedDialog.svelte'
  import { ManagerService } from '../bindings/github.com/quiro90/unicorn/installer'
  import Icon from './components/Icon.svelte'
  import Logo from './components/Logo.svelte'
  import Wizard from './views/Wizard.svelte'
  import Update from './views/Update.svelte'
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

  // Go necesita saberlo para frenar Alt+F4 y el cierre desde la barra de tareas
  $effect(() => {
    ManagerService.SetUnsaved(app.unsaved).catch(() => {})
  })

  $effect(() => {
    document.body.classList.toggle('dark', app.dark)
    document.documentElement.lang = app.lang
  })

  function keydown(e: KeyboardEvent) {
    if (app.setup || app.state?.foreign || !e.ctrlKey || document.querySelector('.modal-bg')) return
    const n = Number(e.key)
    if (n >= 1 && n <= pages.length) {
      app.requestPage(pages[n - 1])
      e.preventDefault()
    }
  }
</script>

<svelte:window onkeydown={keydown} />

{#if app.uninstalled}
  <div class="app solo">
    <main class="main"><TitleBar label={app.t('Desinstalado', 'Uninstalled')} /><div class="scroll"><div class="inner">
      <section class="glass intro">
        <div class="hero-art"><Logo /></div>
        <h1>{app.t('Unicorn se desinstaló.', 'Unicorn was uninstalled.')}</h1>
        <p>{app.t('Cerrá el Manager para terminar de borrar su carpeta.', 'Close the Manager to finish removing its folder.')}</p>
        <button type="button" class="btn primary" onclick={app.close}><Icon name="close" />{app.t('Cerrar', 'Close')}</button>
      </section>
    </div></div></main>
  </div>
{:else if !app.state}
  <div class="app solo"><main class="main"><TitleBar label="…" /><div class="scroll"><div class="inner">
    {#if loadError}<div class="notice error">{loadError}</div>{/if}
  </div></div></main></div>
{:else if app.state.foreign && !app.setup}
  <div class="app solo">
    <main class="main"><TitleBar label={app.t('Instalación', 'Installation')} /><div class="scroll"><div class="inner"><Update /></div></div></main>
  </div>
{:else if app.setup}
  <div class="app solo">
    <main class="main"><TitleBar label={app.t('Instalación', 'Installation')} /><div class="scroll"><div class="inner"><Wizard /></div></div></main>
  </div>
{:else}
  <div class="app">
    <Sidebar />
    <main class="main"><TitleBar label={app.t(...labels[app.page])} /><div class="scroll"><div class="inner">
      {#key app.page}<View />{/key}
    </div></div></main>
  </div>
  <OperationModal />
  <UnsavedDialog />
{/if}

{#if app.toast}
  {@const action = app.toast.action}
  <div class="toast" class:error={app.toast.error} role="status">{app.toast.text}{#if action}<button type="button" class="toast-action" onclick={action.run}>{action.label}</button>{/if}</div>
{/if}
