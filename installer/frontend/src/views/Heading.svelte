<script lang="ts">
  import type { Snippet } from 'svelte'
  let { eyebrow, title, text, action }: { eyebrow: string; title: string; text: string; action?: Snippet } = $props()
</script>

<div class="heading">
  <div><div class="eyebrow">{eyebrow}</div><h1 tabindex="-1">{title}</h1><p>{text}</p></div>
  {#if action}{@render action()}{/if}
</div>
