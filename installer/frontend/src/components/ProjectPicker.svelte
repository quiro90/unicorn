<script lang="ts">
  // Selector de proyecto con búsqueda. Cerrado muestra lo elegido; abierto se escribe en el mismo
  // campo y la lista, debajo, trae «todos» primero y después los proyectos que coinciden: los que
  // contienen lo escrito tal cual arriba y los aproximados después, cada grupo en el orden
  // recibido (lib/filter.ts `rank`, el mismo filtro de Memorias). Recibe rutas: no sabe de qué
  // vista es. Al cerrar, lo escrito se descarta.
  import { app } from '../lib/app.svelte'
  import { rank } from '../lib/filter'
  import Icon from './Icon.svelte'

  let { value = $bindable(''), projects, allLabel, label }: {
    // '' es «todos»; si no, la ruta elegida
    value: string; projects: string[]; allLabel: string; label: string
  } = $props()

  type Option = { value: string; folder: string; path: string }

  const id = $props.id()
  let root: HTMLDivElement
  let open = $state(false)
  let query = $state('')
  let active = $state(0)

  const options = $derived.by((): Option[] => {
    const found = projects
      .flatMap((path) => {
        const level = rank(path, query)
        return level === null ? [] : [{ path, level }]
      })
      .sort((a, b) => a.level - b.level)
    return [{ value: '', folder: allLabel, path: '' }, ...found.map(({ path }) => ({ value: path, folder: folder(path), path }))]
  })
  const nothing = $derived(query.trim() !== '' && options.length === 1)

  // la opción activa queda a la vista al moverse con el teclado
  $effect(() => {
    if (open) document.getElementById(`${id}-${active}`)?.scrollIntoView({ block: 'nearest' })
  })

  function folder(path: string): string {
    return path.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || path
  }

  function show() {
    if (open) return
    query = ''
    open = true
    active = Math.max(0, options.findIndex((o) => o.value === value))
  }

  function close() {
    open = false
    query = ''
  }

  function choose(option: Option) {
    value = option.value
    close()
  }

  function filter(text: string) {
    show()
    query = text
    active = 0
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault()
      if (!open) return show()
      const step = e.key === 'ArrowDown' ? 1 : -1
      active = (active + step + options.length) % options.length
    } else if (e.key === 'Enter' && open) {
      e.preventDefault()
      choose(options[active])
    } else if (e.key === 'Escape' && open) {
      // Esc cierra la lista, no lo que la contiene
      e.stopPropagation()
      close()
    } else if (e.key === 'Tab') {
      close()
    }
  }

  function outside(e: PointerEvent) {
    if (open && !root.contains(e.target as Node)) close()
  }
</script>

<svelte:window onpointerdown={outside} />

<div class="picker" class:open bind:this={root}>
  <input class="search" type="text" role="combobox" aria-label={label} aria-expanded={open} aria-controls={`${id}-list`} aria-autocomplete="list"
    aria-activedescendant={open ? `${id}-${active}` : undefined} title={value || allLabel}
    placeholder={app.t('Escribí para filtrar', 'Type to filter')} value={open ? query : value || allLabel}
    onclick={show} oninput={(e) => filter(e.currentTarget.value)} onkeydown={keydown} />
  <span class="chevron"><Icon name="chevron" /></span>
  {#if open}
    <ul class="list glass" id={`${id}-list`} role="listbox" aria-label={label}>
      {#each options as o, i (o.value)}
        <!-- svelte-ignore a11y_click_events_have_key_events: el teclado lo maneja el campo (combobox) -->
        <li id={`${id}-${i}`} role="option" aria-selected={o.value === value} class:active={i === active} title={o.path || undefined}
          onpointerdown={(e) => e.preventDefault()} onpointermove={() => (active = i)} onclick={() => choose(o)}>
          <span class="folder">{o.folder}</span>
          {#if o.path}<span class="path mono">{o.path}</span>{/if}
        </li>
      {/each}
      {#if nothing}<li class="empty" role="presentation">{app.t('Ningún proyecto coincide.', 'No project matches.')}</li>{/if}
    </ul>
  {/if}
</div>

<style>
  .picker { position: relative; width: 100%; min-width: 0 }
  .picker input { max-width: none; padding-right: 36px; text-overflow: ellipsis; cursor: pointer }
  .picker.open input { cursor: text }
  .chevron { position: absolute; right: 12px; top: 50%; width: 15px; height: 15px; transform: translateY(-50%) rotate(90deg); color: var(--muted); pointer-events: none; display: grid }
  .open .chevron { transform: translateY(-50%) rotate(-90deg) }
  .list { position: absolute; left: 0; right: 0; top: calc(100% + 6px); z-index: 20; max-height: 320px; overflow-y: auto; margin: 0; padding: 6px; list-style: none; border-radius: 12px }
  .list li { padding: 7px 10px; border-radius: 8px; cursor: pointer; min-width: 0 }
  .list li.active { background: #23b99d18 }
  .list li[aria-selected='true'] .folder { color: var(--deep) }
  .folder { display: block; font-weight: 650; overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
  .path { display: block; margin-top: 2px; font-size: 11px; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
  .list li.empty { color: var(--muted); cursor: default }
</style>
