<script lang="ts">
  // Un texto que se corrige en su lugar: el campo hereda fuente, tamaño y color de lo que
  // reemplaza, con el borde de los campos de la app (.inline-edit en app.css), y crece con el
  // texto. Enter guarda y Esc cancela; Esc no llega al diálogo, que si no se cerraría. Enter
  // durante una composición (IME) la confirma, no guarda.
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
    if (e.key === 'Enter' && !e.isComposing) {
      e.preventDefault()
      onsave()
    } else if (e.key === 'Escape') {
      e.stopPropagation()
      oncancel()
    }
  }
</script>

<textarea class="inline-edit" rows="1" aria-label={label} bind:this={field} bind:value oninput={fit} onkeydown={keydown}></textarea>
