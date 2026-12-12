<script lang="ts">
  // Los grupos de notas repetidas que encontró un análisis, con cada copia y lo que quedaría. Acá
  // se elige; aplicar es el mismo botón y la misma selección que en la tarjeta (`duplicates`).
  import { app } from '../lib/app.svelte'
  import type { Duplicates } from '../lib/duplicates.svelte'
  import type { SessionsDuplicateGroup } from '../../bindings/github.com/quiro90/unicorn/installer'
  import Icon from './Icon.svelte'
  import Modal from './Modal.svelte'

  let { duplicates, disabled, onapply, onclose }: {
    duplicates: Duplicates
    disabled: boolean
    onapply: () => void
    onclose: () => void
  } = $props()

  const sections = $derived([
    {
      topics: duplicates.topics('verified'),
      title: app.t('Comprobados', 'Verified'),
      text: app.t('Salieron del mismo tramo de conversación: el modelo repitió la idea.', 'They came from the same stretch of conversation: the model repeated the idea.'),
    },
    {
      topics: duplicates.topics('possible'),
      title: app.t('Posibles', 'Possible'),
      text: app.t('Dicen lo mismo en momentos distintos. Puede ser algo que pasó dos veces: combinarlos conserva todas las fechas, pero deja una sola línea.', 'They say the same at different times. It may have happened twice: combining them keeps every date but leaves a single line.'),
    },
  ].filter((s) => s.topics.length))

  const copies = (g: SessionsDuplicateGroup) => (g.lines ?? []).flatMap((l) => (l.origins ?? []).map((o) => ({ ...o, text: l.text })))
</script>

<Modal title={app.t('Notas repetidas', 'Repeated notes')} size="large" {onclose}>
  {#if duplicates.expired}<div class="notice"><Icon name="info" />{app.t('La memoria cambió desde este análisis. Analizá de nuevo para combinar.', 'The memory changed since this analysis. Analyze again to combine.')}</div>{/if}
  {#each sections as section (section.title)}
    <section>
      <h3>{section.title}</h3>
      <p>{section.text}</p>
      {#each section.topics as t (t.project + '\n' + t.topic)}
        <p class="meta topic"><strong>{t.topic}</strong> · <span class="mono">{t.project}</span></p>
        {#each t.groups as g (g.fingerprint)}
          {@const origins = copies(g)}
          <div class="group">
            <label>
              <input type="checkbox" checked={duplicates.chosen.includes(g.fingerprint)} disabled={disabled || duplicates.expired || duplicates.working !== null} onchange={() => duplicates.toggle(g.fingerprint)} />
              <span>{g.lines?.[0]?.text}</span>
            </label>
            <details>
              <summary>{app.t(`${g.lines?.length} líneas iguales: queda esta, con ${origins.length} apariciones`, `${g.lines?.length} equal lines: this one stays, with ${origins.length} appearances`)}</summary>
              <ul>
                {#each origins as o}
                  <li>{o.text}<small>{o.at || app.t('Sin fecha', 'No date')} · {o.agent} · <span class="mono">{o.session}</span></small></li>
                {/each}
              </ul>
            </details>
          </div>
        {/each}
      {/each}
    </section>
  {/each}
  {#snippet actions()}
    <button type="button" class="btn" onclick={onclose}>{app.t('Cerrar', 'Close')}</button>
    <button type="button" class="btn primary" disabled={disabled || !duplicates.applicable} onclick={onapply}>{app.t('Aplicar combinación', 'Apply combination')} ({duplicates.chosen.length})</button>
  {/snippet}
</Modal>

<style>
  section + section { margin-top: 20px }
  .topic { margin: 12px 0 4px }
  .group { border-top: 1px solid var(--line); padding: 9px 0 }
  .group label { display: flex; align-items: flex-start; gap: 9px; cursor: pointer; overflow-wrap: anywhere }
  .group input { flex: none; margin-top: 2px }
  details { margin: 5px 0 0 24px; font-size: 12px; color: var(--muted) }
  summary { cursor: pointer }
  ul { margin: 6px 0 0 18px; padding: 0 }
  li { margin: 5px 0; overflow-wrap: anywhere }
  li small { display: block }
</style>
