<script lang="ts">
  // Operación del administrador (aplicar, reaplicar, revisar modelos) en un diálogo con su
  // registro; se cierra cuando terminó. Las de aviso discreto van en OperationToast.
  import { app } from '../lib/app.svelte'
  import Modal from './Modal.svelte'
  import OperationLog from './OperationLog.svelte'
  const op = $derived(app.op)
  function close() {
    if (!op?.running) app.op = null
  }
</script>

{#if op && !op.notice}
  <Modal title={op.title} size="wide" closable={!op.running} onclose={close}>
    <OperationLog />
    {#snippet actions()}
      <button type="button" class="btn primary" disabled={op.running} onclick={close}>{op.running ? app.t('Trabajando…', 'Working…') : app.t('Cerrar', 'Close')}</button>
    {/snippet}
  </Modal>
{/if}
