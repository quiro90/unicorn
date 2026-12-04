<script lang="ts">
  // Diálogo modal: atrapa el foco mientras está abierto, Esc lo cierra y al cerrarse devuelve
  // el foco a donde estaba.
  import type { Snippet } from 'svelte'
  import { onMount } from 'svelte'
  let { title, wide = false, onclose, children, actions }: {
    title: string; wide?: boolean; onclose: () => void; children: Snippet; actions?: Snippet
  } = $props()
  let box: HTMLDivElement
  const focusable = 'button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), [tabindex]:not([tabindex="-1"])'

  onMount(() => {
    const previous = document.activeElement as HTMLElement | null
    const first = box.querySelector<HTMLElement>('input, select') ?? box.querySelector<HTMLElement>(focusable)
    first?.focus()
    return () => previous?.focus()
  })

  function keydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation()
      onclose()
      return
    }
    if (e.key !== 'Tab') return
    const items = [...box.querySelectorAll<HTMLElement>(focusable)]
    if (items.length === 0) return
    const first = items[0], last = items[items.length - 1]
    if (e.shiftKey && document.activeElement === first) { last.focus(); e.preventDefault() }
    else if (!e.shiftKey && document.activeElement === last) { first.focus(); e.preventDefault() }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="modal-bg" onkeydown={keydown}>
  <div class="modal" class:wide role="dialog" aria-modal="true" aria-labelledby="modal-title" bind:this={box}>
    <h2 id="modal-title">{title}</h2>
    {@render children()}
    {#if actions}<div class="foot right">{@render actions()}</div>{/if}
  </div>
</div>
