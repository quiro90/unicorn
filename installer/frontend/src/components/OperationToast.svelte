<script lang="ts">
  // Operación larga (activar o calibrar la memoria de sesiones) como aviso en una esquina: la
  // ventana se sigue usando, moviendo y minimizando mientras tanto. El registro completo se
  // despliega con «Ver detalle»; al terminar queda «Listo» o el error hasta cerrarlo.
  import { app } from '../lib/app.svelte'
  import Icon from './Icon.svelte'
  import OperationLog from './OperationLog.svelte'

  let open = $state(false)
  const op = $derived(app.op)
  const percent = $derived(op?.progress && op.progress.total > 0 ? Math.min(100, Math.round((op.progress.done * 100) / op.progress.total)) : 0)

  function close() {
    if (!op?.running) {
      app.op = null
      open = false
    }
  }
</script>

{#if op?.notice}
  <aside class="op-notice glass" class:failed={!op.running && op.error} role="status" aria-live="polite">
    <div class="head">
      <span class="tile-icon"><Icon name={op.running ? 'refresh' : op.error ? 'info' : 'check'} /></span>
      <div class="body">
        <strong>{op.title}</strong>
        <small>{op.running ? (op.progress ? `${op.progress.label} · ${percent}%` : app.t('Trabajando…', 'Working…')) : op.error ? app.t('Falló', 'Failed') : app.t('Listo', 'Done')}</small>
      </div>
      {#if !op.running}
        <button type="button" class="windowbtn" aria-label={app.t('Cerrar aviso', 'Close notice')} onclick={close}><Icon name="close" /></button>
      {/if}
    </div>
    {#if !open}
      <div class="progress-track"><div class="progress-fill" class:busy={op.running && !op.progress} style="width:{op.running ? percent : 100}%"></div></div>
    {:else}
      <div class="detail"><OperationLog /></div>
    {/if}
    <button type="button" class="btn small more" onclick={() => (open = !open)}>{open ? app.t('Ocultar detalle', 'Hide details') : app.t('Ver detalle', 'Show details')}</button>
  </aside>
{/if}

<style>
  .op-notice { position: fixed; top: 84px; right: 28px; width: min(360px, calc(100vw - 56px)); padding: 14px; z-index: 15; display: grid; gap: 10px }
  .op-notice.failed { border-color: #f0cdd1 }
  .head { display: flex; align-items: center; gap: 10px }
  .head .body { flex: 1; min-width: 0; display: grid }
  .head small { color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
  .op-notice .tile-icon { width: 32px; height: 32px }
  .detail { max-height: 260px; overflow: auto }
  .more { justify-self: end }
</style>
