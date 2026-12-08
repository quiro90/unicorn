<script lang="ts">
  // Navegación del administrador: flechas arriba/abajo entre secciones y Ctrl+1…8 desde
  // cualquier lugar (App.svelte).
  import { app, pages, type Page } from '../lib/app.svelte'
  import type { IconName } from '../lib/icons'
  import Icon from './Icon.svelte'
  import Logo from './Logo.svelte'

  const nav: Record<Page, [IconName, string, string]> = {
    home: ['home', 'Resumen', 'Overview'],
    agents: ['bot', 'Agentes', 'Agents'],
    api: ['key', 'Servicios API', 'API services'],
    stats: ['chart', 'Estadísticas', 'Statistics'],
    memory: ['brain', 'Memorias', 'Memories'],
    installed: ['database', 'Instalados', 'Installed'],
    settings: ['settings', 'Configuración', 'Settings'],
    advanced: ['sliders', 'Avanzado', 'Advanced'],
  }
  let list: HTMLElement

  function arrows(e: KeyboardEvent) {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
    const buttons = [...list.querySelectorAll<HTMLElement>('button')]
    const i = buttons.indexOf(document.activeElement as HTMLElement)
    if (i < 0) return
    buttons[(i + (e.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length].focus()
    e.preventDefault()
  }
</script>

<aside class="sidebar">
  <div class="brand"><span class="mark"><Logo /></span><div><b>unicorn</b><small>Manager</small></div></div>
  <div class="nav-label">{app.t('ESPACIO LOCAL', 'LOCAL SPACE')}</div>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <nav class="nav" bind:this={list} onkeydown={arrows} aria-label={app.t('Secciones', 'Sections')}>
    {#each pages as id, i (id)}
      {@const [icon, es, en] = nav[id]}
      <button type="button" class:active={app.page === id} aria-current={app.page === id ? 'page' : undefined}
        title={`Ctrl+${i + 1}`} onclick={() => app.requestPage(id)}>
        <Icon name={icon} /><span>{app.t(es, en)}</span>
        {#if app.op?.place === id && app.op.running}<span class="busy-dot" title={app.op.title}></span>
        {:else if (id === 'agents' && app.agentsDirty) || (id === 'api' && app.apiDirty)}<span class="dirty-dot" title={app.t('Cambios sin aplicar', 'Unapplied changes')}></span>{/if}
      </button>
    {/each}
  </nav>
  <div class="spacer"></div>
  <div class="local">
    <span class="dot"></span>
    <div><strong>{app.t('Instalación detectada', 'Installation found')}</strong><small class="mono">{app.state?.home}</small></div>
  </div>
  <div class="shortcuts"><kbd>Ctrl</kbd>+<kbd>1…8</kbd> {app.t('secciones', 'sections')} · <kbd>Esc</kbd> {app.t('cerrar diálogo', 'close dialog')}</div>
</aside>
