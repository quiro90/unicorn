<script lang="ts">
  // Tarjeta «Espacio» de la relación de archivos: cuánto ocupa frente a su tope y el botón para vaciarla.
  import { app, fmt } from '../lib/app.svelte'
  import Icon from './Icon.svelte'

  let { size, budgetMb, text, emptyLabel, disabled, onempty }: {
    size: number; budgetMb: number; text: string; emptyLabel: string; disabled: boolean; onempty: () => void
  } = $props()

  const usedPct = $derived(budgetMb > 0 ? Math.min(100, (100 * size) / (budgetMb * 1048576)) : 0)
</script>

<div class="glass card">
  <h2>{app.t('Espacio', 'Space')}</h2>
  <div class="split" role="img" aria-label={app.t('Espacio usado', 'Space used')}><i class="a" style="width:{usedPct}%"></i><i class="b" style="width:{100 - usedPct}%"></i></div>
  <p>{text}</p>
  <p class="meta">{app.t('Tope', 'Limit')}: {fmt.num(budgetMb)} MB · <button type="button" class="link" onclick={() => app.requestPage('advanced', 'files')}>{app.t('Ajustar en Avanzado', 'Adjust in Advanced')}</button></p>
  <div class="foot">
    <button type="button" class="btn danger" {disabled} onclick={onempty}><Icon name="trash" />{emptyLabel}</button>
  </div>
</div>
