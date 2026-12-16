<script lang="ts" generics="T extends { name: string; label: string }">
  // Lista de proveedores que se ordena arrastrando la agarradera o con las flechas. Solo se mueven
  // los que movable acepta, y entre ellos; qué hacer con el orden nuevo lo decide quien la usa.
  import type { Snippet } from 'svelte'
  import { app } from '../lib/app.svelte'
  import { monogram } from '../lib/format'

  let { rows, movable, onmove, row, footer }: {
    rows: T[]
    movable: (item: T) => boolean
    // source pasa a ocupar el lugar de target
    onmove: (source: T, target: T) => void
    row: Snippet<[T]>
    footer?: Snippet
  } = $props()

  let dragging = $state<T | null>(null)

  function drop(target: T) {
    if (dragging && dragging.name !== target.name && movable(target)) onmove(dragging, target)
    dragging = null
  }

  function step(e: KeyboardEvent, item: T) {
    if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return
    e.preventDefault()
    const order = rows.filter(movable)
    const target = order[order.findIndex((r) => r.name === item.name) + (e.key === 'ArrowUp' ? -1 : 1)]
    if (target) onmove(item, target)
  }
</script>

<div class="list">
  {#each rows as item (item.name)}
    <div class="listrow" role="group"
      ondragover={(e) => { if (dragging && movable(item)) e.preventDefault() }}
      ondrop={(e) => { e.preventDefault(); drop(item) }}>
      {#if movable(item)}
        <button type="button" class="grip" draggable="true" aria-label={app.t('Mover ' + item.label, 'Move ' + item.label)}
          ondragstart={(e) => { dragging = item; e.dataTransfer?.setData('text/plain', item.name) }}
          ondragend={() => dragging = null}
          onkeydown={(e) => step(e, item)}>⠿</button>
      {/if}
      <span class="tile-icon">{monogram(item.label)}</span>
      {@render row(item)}
    </div>
  {/each}
  {@render footer?.()}
</div>

<style>
  .grip { flex: none; cursor: grab; padding: 4px; color: inherit; background: transparent; border: 0 }
  .grip:active { cursor: grabbing }
</style>
