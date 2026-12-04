<script lang="ts">
  import { icons, type IconName } from '../lib/icons'
  let { name }: { name: IconName } = $props()
</script>

<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{@html icons[name]}</svg>
