<script module lang="ts">
  let opened = 0
</script>

<script lang="ts">
  // Diálogo modal: atrapa el foco mientras está abierto; la cruz, Esc o un clic en el fondo lo
  // cierran, y al cerrarse devuelve el foco a donde estaba. `large` es para ver y gestionar
  // listas: ancho fijo, el alto acompaña al contenido y solo el cuerpo scrollea.
  import type { Snippet } from 'svelte'
  import { onMount } from 'svelte'
  import { app } from '../lib/app.svelte'
  import Icon from './Icon.svelte'
  // `tools` va en la cabecera, entre el título y la cruz: un buscador queda fijo mientras la lista scrollea.
  // `heading` reemplaza el texto del título (un título que se edita); `title` sigue nombrando el diálogo.
  let { title, subtitle = '', size = 'normal', closable = true, onclose, children, actions, tools, heading }: {
    title: string; subtitle?: string; size?: 'normal' | 'wide' | 'large'; closable?: boolean
    onclose: () => void; children: Snippet; actions?: Snippet; tools?: Snippet; heading?: Snippet
  } = $props()
  let box: HTMLDivElement
  // los diálogos se pueden encimar (un tema sobre la lista de temas): cada título con su id
  const titleId = `modal-title-${++opened}`
  const focusable = 'button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), [tabindex]:not([tabindex="-1"])'

  onMount(() => {
    const previous = document.activeElement as HTMLElement | null
    // como antes de la cruz: primero un campo, si no el primer control del contenido o del pie
    const content = [...box.querySelectorAll<HTMLElement>(focusable)].filter((el) => !el.closest('.modal-head'))
    const first = box.querySelector<HTMLElement>('.modal-tools input, .modal-body input, .modal-body select') ?? content[0] ?? box.querySelector<HTMLElement>(focusable)
    first?.focus()
    return () => previous?.focus()
  })

  function keydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation()
      onclose()
      return
    }
    if (e.key !== 'Tab') return
    const items = [...box.querySelectorAll<HTMLElement>(focusable)]
    if (items.length === 0) return
    const first = items[0], last = items[items.length - 1]
    if (e.shiftKey && document.activeElement === first) { last.focus(); e.preventDefault() }
    else if (!e.shiftKey && document.activeElement === last) { first.focus(); e.preventDefault() }
  }

  // solo el fondo: un clic que empieza o termina dentro del diálogo no lo cierra
  let downOnBackdrop = false
  const pointerdown = (e: PointerEvent) => (downOnBackdrop = e.target === e.currentTarget)
  function backdropClick(e: MouseEvent) {
    if (downOnBackdrop && e.target === e.currentTarget) onclose()
    downOnBackdrop = false
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div class="modal-bg" onkeydown={keydown} onpointerdown={pointerdown} onclick={backdropClick}>
  <div class="modal {size}" role="dialog" aria-modal="true" aria-labelledby={titleId} bind:this={box}>
    <div class="modal-head">
      <div class="modal-title">
        <h2 id={titleId} aria-label={heading ? title : undefined}>{#if heading}{@render heading()}{:else}{title}{/if}</h2>
        {#if subtitle}<p class="mono" title={subtitle}>{subtitle}</p>{/if}
      </div>
      {#if tools}<div class="modal-tools">{@render tools()}</div>{/if}
      {#if closable}<button type="button" class="windowbtn" onclick={onclose} aria-label={app.t('Cerrar', 'Close')} title={app.t('Cerrar', 'Close')}><Icon name="close" /></button>{/if}
    </div>
    <div class="modal-body">{@render children()}</div>
    {#if actions}<div class="foot right">{@render actions()}</div>{/if}
  </div>
</div>
