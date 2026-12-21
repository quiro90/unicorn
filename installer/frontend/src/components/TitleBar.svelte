<script lang="ts">
  // Barra propia de la ventana sin marco: se arrastra desde cualquier punto libre.
  import { app } from '../lib/app.svelte'
  import Icon from './Icon.svelte'
  import ReleaseButton from './ReleaseButton.svelte'
  let { label }: { label: string } = $props()
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<header class="topbar" ondblclick={app.toggleMaximise}>
  <div class="crumb">Unicorn<Icon name="chevron" />{label}</div>
  <button type="button" class="hub-link" onclick={app.openHub} ondblclick={(e) => e.stopPropagation()}
    aria-label={app.t('Abrir Unicorn Hub en el navegador', 'Open Unicorn Hub in your browser')}
    title={app.t('Abrir Unicorn Hub en el navegador', 'Open Unicorn Hub in your browser')}>
    <span aria-hidden="true">🦄</span>Unicorn Hub<Icon name="external" />
  </button>
  <div class="top-actions">
    {#if app.release.visible}<ReleaseButton />{/if}
    <span class="pill"><Icon name="shield" />{app.t('Solo local', 'Local only')}</span>
    {#if app.state?.managerVersion}<span class="pill" title={app.t('Versión de Unicorn Manager', 'Unicorn Manager version')}>{app.state.managerVersion}</span>{/if}
    <button type="button" class="windowbtn" onclick={() => app.toggleTheme()} aria-label={app.t('Cambiar tema', 'Toggle theme')} title={app.t('Cambiar tema', 'Toggle theme')}><Icon name={app.dark ? 'sun' : 'moon'} /></button>
    <span class="window-divider"></span>
    <button type="button" class="windowbtn" onclick={app.minimise} aria-label={app.t('Minimizar', 'Minimize')}><Icon name="minimize" /></button>
    <button type="button" class="windowbtn" onclick={app.toggleMaximise} aria-label={app.t('Maximizar', 'Maximize')}><Icon name="maximize" /></button>
    <button type="button" class="windowbtn close" onclick={app.close} aria-label={app.t('Cerrar', 'Close')} aria-disabled={app.busy}
      title={app.busy ? app.t('No se puede cerrar mientras hay una operación en curso', 'Cannot close while an operation is running') : app.t('Cerrar', 'Close')}><Icon name="close" /></button>
  </div>
</header>
