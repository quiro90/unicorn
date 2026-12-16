<script lang="ts" module>
  // Confirmation es lo que se pregunta antes de una acción que no se deshace (borrar, descargar,
  // activar). danger pinta el botón en rojo; si no, es la acción principal. items son las rutas a
  // las que se aplica, todas a la vista.
  export type Confirmation = { title: string; text: string; items?: string[]; label: string; danger?: boolean; action: () => Promise<unknown> }
</script>

<script lang="ts">
  // Diálogo de confirmación: Cancelar lo cierra; confirmar lo cierra primero y después corre la
  // acción, así un error de la acción no deja el diálogo abierto.
  import { app } from '../lib/app.svelte'
  import Modal from './Modal.svelte'

  let { request = $bindable() }: { request: Confirmation | null } = $props()

  async function confirm(c: Confirmation) {
    request = null
    await c.action()
  }
</script>

{#if request}
  {@const c = request}
  <Modal title={c.title} onclose={() => (request = null)}>
    <p>{c.text}</p>
    {#if c.items}<ul>{#each c.items as item (item)}<li class="mono">{item}</li>{/each}</ul>{/if}
    {#snippet actions()}
      <button type="button" class="btn" onclick={() => (request = null)}>{app.t('Cancelar', 'Cancel')}</button>
      <button type="button" class="btn" class:danger={c.danger ?? true} class:primary={!(c.danger ?? true)} onclick={() => confirm(c)}>{c.label}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  ul { margin: 12px 0 0; padding-left: 18px }
  li { margin: 4px 0 }
</style>
