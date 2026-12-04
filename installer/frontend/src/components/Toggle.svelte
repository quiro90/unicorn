<script lang="ts">
  // Interruptor accesible: Espacio o Enter lo cambia, como un botón.
  let { on, label, disabled = false, onchange }: { on: boolean; label: string; disabled?: boolean; onchange: (on: boolean) => void } = $props()
</script>

<button type="button" class="switch" role="switch" aria-checked={on} aria-label={label} {disabled} onclick={() => onchange(!on)}></button>
