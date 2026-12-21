<script lang="ts">
  import { app } from '../lib/app.svelte'
  const release = app.release
  const tag = $derived(release.tag)
  const phase = $derived(release.phase)
  const busy = $derived(app.busy)
  const label = $derived.by(() => {
    switch (phase) {
      case 'download': return app.t(`Descargando ${tag} · ${release.percent} %`, `Downloading ${tag} · ${release.percent}%`)
      case 'prepare': return app.t(`Preparando ${tag}…`, `Preparing ${tag}…`)
      case 'ready': return app.t(`Nueva versión ${tag} lista para instalar. Hacé clic para abrirla`, `New version ${tag} ready to install. Click to open it`)
      case 'open': return app.t(`Abriendo ${tag}…`, `Opening ${tag}…`)
      default: return app.t(`Nueva versión ${tag} disponible`, `New version ${tag} available`)
    }
  })
</script>

<span class="release">
  <button type="button" aria-label={label} aria-disabled={busy} class:ready={phase === 'ready'}
    onclick={() => !busy && release.click()} ondblclick={(e) => e.stopPropagation()}>
    <svg viewBox="0 0 28 28" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.7">
      <circle cx="14" cy="14" r="12" opacity=".4" />
      {#if phase === 'download'}
        <circle cx="14" cy="14" r="12" pathLength="100" stroke-dasharray={release.percent + ' 100'} transform="rotate(-90 14 14)" />
      {/if}
      <path d={phase === 'ready' ? 'm8 14 4 4 8-9' : 'M14 7v11m-5-5 5 5 5-5M8 21h12'} />
    </svg>
  </button>
  <span class="hint" role="tooltip">{label}</span>
</span>

<style>
  .release { position: relative; display: inline-flex; --wails-draggable: no-drag; }
  button { display: grid; place-items: center; border: 0; background: transparent; color: inherit; padding: 2px; cursor: pointer; }
  svg { width: 26px; height: 26px; }
  .hint { display: none; position: absolute; z-index: 10; top: 100%; right: 0; padding: .5rem .7rem; white-space: nowrap; border-radius: .5rem; background: var(--ink); color: var(--panel); }
  .release:hover .hint, .release:focus-within .hint { display: block; }
  @media (prefers-reduced-motion: no-preference) {
    .ready { animation: pulse 1.7s ease-in-out infinite; }
    @keyframes pulse { 50% { opacity: .55; } }
  }
</style>

