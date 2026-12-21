<script lang="ts">
  // Pie de una lista paginada: el rango que se ve y Anterior / Siguiente.
  import { app, fmt } from '../lib/app.svelte'
  import { PAGE, type ProjectListing } from '../lib/listing.svelte'

  let { listing }: { listing: ProjectListing<{ total: number }> } = $props()
</script>

{#if listing.data}
  {@const total = listing.data.total}
  <small class="range">{total ? listing.offset + 1 : 0}–{Math.min(listing.offset + PAGE, total)} {app.t('de', 'of')} {fmt.num(total)}</small>
  <button type="button" class="btn small" disabled={listing.offset === 0} onclick={() => listing.page(-1)}>{app.t('Anterior', 'Previous')}</button>
  <button type="button" class="btn small" disabled={listing.offset + PAGE >= total} onclick={() => listing.page(1)}>{app.t('Siguiente', 'Next')}</button>
{/if}

<style>
  .range { margin-right: auto; color: var(--muted) }
</style>
