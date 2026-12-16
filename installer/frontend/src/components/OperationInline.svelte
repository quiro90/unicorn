<script lang="ts">
  // Operación del administrador (aplicar, reaplicar, revisar o descargar, activar o calibrar)
  // dentro de la página que la lanzó: la ventana se sigue usando y solo se deshabilita lo que no
  // se puede hacer a la vez. Si se cambia de página y se vuelve, sigue acá (vive en app.op). El
  // registro se despliega con «Ver detalle»; al terminar queda «Listo», con los próximos pasos
  // si los hay, o el error hasta cerrarlo.
  import { app } from '../lib/app.svelte'
  import { percent } from '../lib/format'
  import type { Page } from '../lib/navigation'
  import Icon from './Icon.svelte'
  import OperationLog from './OperationLog.svelte'
  import NextSteps from './NextSteps.svelte'

  let { place }: { place: Page } = $props()
  let open = $state(false)
  const op = $derived(app.op?.place === place ? app.op : null)
  const percentDone = $derived(percent(op))

  function close() {
    if (!op?.running) {
      app.op = null
      open = false
    }
  }
</script>

{#if op}
  <div class="op-inline" class:failed={!op.running && op.error} role="status" aria-live="polite">
    <div class="head">
      <span class="tile-icon"><Icon name={op.running ? 'refresh' : op.error ? 'info' : 'check'} /></span>
      <div class="body">
        <strong>{op.title}</strong>
        <small>{op.running ? (op.progress ? `${op.progress.label} · ${percentDone}%` : app.t('Trabajando…', 'Working…')) : op.error ? app.t('Falló', 'Failed') : app.t('Listo', 'Done')}</small>
      </div>
      <button type="button" class="btn small" onclick={() => (open = !open)}>{open ? app.t('Ocultar detalle', 'Hide details') : app.t('Ver detalle', 'Show details')}</button>
      {#if !op.running}
        <button type="button" class="windowbtn" aria-label={app.t('Cerrar', 'Close')} onclick={close}><Icon name="close" /></button>
      {/if}
    </div>
    {#if open}
      <div class="detail"><OperationLog /></div>
    {:else}
      {#if op.error}
        <div class="notice error" role="alert">{op.error}</div>
      {:else}
        <div class="progress-track"><div class="progress-fill" class:busy={op.running && !op.progress} style="width:{op.running ? percentDone : 100}%"></div></div>
      {/if}
    {/if}
    {#if !op.running && !op.error}<NextSteps steps={op.next} />{/if}
  </div>
{/if}

<style>
  .op-inline { display: grid; gap: 10px; margin-top: 14px; padding: 12px; border: 1px solid var(--line); border-radius: 14px }
  .op-inline.failed { border-color: #f0cdd1 }
  .head { display: flex; align-items: center; gap: 10px }
  .head .body { flex: 1; min-width: 0; display: grid }
  .head small { color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
  .tile-icon { width: 32px; height: 32px }
  .detail { max-height: 260px; overflow: auto }
  .notice { margin: 0 }
</style>
