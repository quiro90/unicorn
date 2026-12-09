<script lang="ts">
  // Un texto que se corrige en su lugar: el campo hereda fuente, tamaño y color de lo que
  // reemplaza, con el borde de los campos de la app (.inline-edit en app.css), y crece con el
  // texto. Enter guarda y Esc cancela; Esc no llega al diálogo, que si no se cerraría.
  import { onMount } from 'svelte'

  let { value = $bindable(), label, focus = false, onsave, oncancel }: {
    value: string; label: string; focus?: boolean; onsave: () => void; oncancel: () => void
  } = $props()
  let field: HTMLTextAreaElement

  onMount(() => {
    fit()
    if (focus) field.focus()
  })

  // el alto acompaña al texto, como el párrafo que reemplaza
  function fit() {
    field.style.height = 'auto'
    field.style.height = `${field.scrollHeight}px`
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === 'Enter') {
      e.preventDefault()
      onsave()
    } else if (e.key === 'Escape') {
      e.stopPropagation()
      oncancel()
    }
  }
</script>

<textarea class="inline-edit" rows="1" aria-label={label} bind:this={field} bind:value oninput={fit} onkeydown={keydown}></textarea>

<style>
  /* el borde y el relleno quedan por fuera del texto, que no se corre de donde estaba */
  .inline-edit { display: block; padding: 2px 8px; margin: -3px 0 -3px -9px; width: calc(100% + 9px); font: inherit; letter-spacing: inherit; resize: none; overflow: hidden }
</style>
