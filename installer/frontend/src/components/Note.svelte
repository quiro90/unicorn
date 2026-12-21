<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from './Icon.svelte'
  let { error = false, children }: { error?: boolean; children: Snippet } = $props()
</script>

<div class="notice" class:error role={error ? 'alert' : 'note'}><Icon name="info" /><span>{@render children()}</span></div>
