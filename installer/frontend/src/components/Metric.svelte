<script lang="ts">
  import Icon from './Icon.svelte'
  import type { IconName } from '../lib/icons'
  let { label, value, sub, icon }: { label: string; value: string; sub: string; icon: IconName } = $props()
</script>

<div class="glass metric"><div class="mi">{label}<Icon name={icon} /></div><b>{value}</b><small>{sub}</small></div>
