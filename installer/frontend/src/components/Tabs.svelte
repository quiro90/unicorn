<script lang="ts" generics="T extends string">
  // Pestañas dentro de una página (Memorias, Instalados, Avanzado). Una muted se ve apagada pero se
  // abre: adentro dice qué le falta.
  import type { IconName } from '../lib/icons'
  import Icon from './Icon.svelte'

  let { tabs, value = $bindable() }: { tabs: { id: T; icon: IconName; label: string; muted?: boolean }[]; value: T } = $props()
</script>

<div class="tabs" role="tablist">
  {#each tabs as tab (tab.id)}
    <button type="button" role="tab" aria-selected={value === tab.id} class:active={value === tab.id} class:muted={tab.muted} onclick={() => (value = tab.id)}>
      <Icon name={tab.icon} />{tab.label}
    </button>
  {/each}
</div>

<style>
  .muted { opacity: .55 }
</style>
