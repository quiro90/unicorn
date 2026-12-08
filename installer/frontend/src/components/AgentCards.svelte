<script lang="ts">
  // Tarjetas de los agentes: interruptor por agente, filtro y perfiles disponibles.
  // Las flechas mueven el foco entre los interruptores.
  import { app, monogram } from '../lib/app.svelte'
  import type { ClientState, ProfileState } from '../../bindings/github.com/quiro90/unicorn/installer'
  import Toggle from './Toggle.svelte'
  import Modal from './Modal.svelte'
  import Icon from './Icon.svelte'

  let filter = $state('')
  let editing = $state<string | null>(null)
  let grid: HTMLDivElement

  const clients = $derived((app.state?.clients ?? []).filter((c) => c.name.toLowerCase().includes(filter.toLowerCase())))
  const initials = (name: string) => monogram(name)

  function kind(c: ClientState): string {
    if (c.hook && c.skill) return 'hook + skill'
    if (c.hook) return app.t('hook · sin ruta de skill', 'hook · no skill path')
    if (c.skill) return 'skill'
    return app.t('sin ruta de skill', 'no skill path')
  }

  function profilesOf(name: string): { list: ProfileState[]; chosen: Set<string> } | null {
    if (name === 'Claude Code') return { list: app.state?.claudeProfiles ?? [], chosen: app.draft.claude }
    if (name === 'Codex') return { list: app.state?.codexProfiles ?? [], chosen: app.draft.codex }
    if (name === 'MiniMax Code') return { list: app.state?.minimaxProfiles ?? [], chosen: app.draft.minimax }
    return null
  }

  function toggle(name: string, on: boolean) {
    if (on) app.draft.clients.add(name)
    else app.draft.clients.delete(name)
  }

  function toggleProfile(chosen: Set<string>, path: string) {
    if (chosen.has(path)) {
      if (chosen.size > 1) chosen.delete(path) // al menos un perfil
    } else chosen.add(path)
  }

  function arrows(e: KeyboardEvent) {
    const keys = ['ArrowDown', 'ArrowRight', 'ArrowUp', 'ArrowLeft']
    if (!keys.includes(e.key)) return
    // desde cualquier control de una tarjeta, al interruptor de la siguiente o la anterior
    const cards = [...grid.querySelectorAll<HTMLElement>('.agent:not(.disabled)')]
    const i = cards.findIndex((card) => card.contains(document.activeElement))
    if (i < 0) return
    const step = e.key === 'ArrowDown' || e.key === 'ArrowRight' ? 1 : -1
    cards[(i + step + cards.length) % cards.length].querySelector<HTMLElement>('.switch')?.focus()
    e.preventDefault()
  }
</script>

<div class="subhead">
  <small>{app.draft.clients.size} {app.t('seleccionados', 'selected')} · <kbd>↑</kbd><kbd>↓</kbd> {app.t('moverse', 'move')} · <kbd>Espacio</kbd> {app.t('marcar', 'toggle')}</small>
  <input class="search" type="search" placeholder={app.t('Filtrar agentes', 'Filter agents')} aria-label={app.t('Filtrar agentes', 'Filter agents')} bind:value={filter} />
</div>
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="agentgrid" bind:this={grid} onkeydown={arrows}>
  {#each clients as c (c.name)}
    {@const usable = c.hook || c.skill}
    {@const profiles = profilesOf(c.name)}
    <div class="glass agent" class:disabled={!usable}>
      <span class="tile-icon">{initials(c.name)}</span>
      <div class="body">
        <h3>{c.name}</h3>
        <span class="tag" class:neutral={!c.skill}>{kind(c)}</span>
        {#if c.detected}<span class="tag neutral">{app.t('detectado', 'detected')}</span>{/if}
        {#if c.note && app.draft.clients.has(c.name)}<small class="note">{c.note}</small>{/if}
        {#if profiles && app.draft.clients.has(c.name) && profiles.list.length > 0}
          <div>
            <button type="button" class="profiles" onclick={() => (editing = c.name)}>
              {profiles.chosen.size} {app.t('perfiles seleccionados · editar', 'profiles selected · edit')}
            </button>
          </div>
        {/if}
      </div>
      <Toggle on={app.draft.clients.has(c.name)} label={c.name} disabled={!usable} onchange={(on) => toggle(c.name, on)} />
    </div>
  {/each}
</div>

<style>
  .note { display: block; margin-top: 6px; color: var(--muted) }
</style>

{#if editing}
  {@const profiles = profilesOf(editing)}
  <Modal title={app.t(`Perfiles de ${editing}`, `${editing} profiles`)} onclose={() => (editing = null)}>
    <p>{app.t('Elegí las carpetas de configuración que reciben la integración (al menos una).', 'Choose the config folders that get the integration (at least one).')}</p>
    {#each profiles?.list ?? [] as p (p.path)}
      <label class="check">
        <input type="checkbox" checked={profiles?.chosen.has(p.path)} onchange={() => profiles && toggleProfile(profiles.chosen, p.path)} />
        <span class="mono">{p.path}</span>
      </label>
    {/each}
    {#snippet actions()}
      <button type="button" class="btn primary" onclick={() => (editing = null)}><Icon name="check" />{app.t('Listo', 'Done')}</button>
    {/snippet}
  </Modal>
{/if}
