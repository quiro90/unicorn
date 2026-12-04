<script lang="ts">
  import { app } from '../lib/app.svelte'
  import type { IconName } from '../lib/icons'
  import Heading from './Heading.svelte'
  import Icon from '../components/Icon.svelte'
  const ideas: [IconName, string, string, string, string][] = [
    ['search', 'Explorar', 'Explore', 'Buscar y filtrar recuerdos por contenido.', 'Search and filter memories by content.'],
    ['clock', 'Revisar', 'Review', 'Consultar antigüedad, recurrencia y uso.', 'See age, recurrence and use.'],
    ['shield', 'Controlar', 'Control', 'Proteger o eliminar recuerdos específicos.', 'Protect or delete specific memories.'],
  ]
</script>

<Heading eyebrow={app.t('Próximamente', 'Soon')} title={app.t('Memorias', 'Memories')} text={app.t('Un espacio para administrar lo que Unicorn recordará.', 'A place to manage what Unicorn will remember.')} />
<div class="glass empty soon-box" aria-disabled="true">
  <div class="tile-icon"><Icon name="brain" /></div>
  <div class="eyebrow">{app.t('En diseño', 'In design')}</div>
  <h1>{app.t('Recordar lo que importa.', 'Remember what matters.')}</h1>
  <p>{app.t('Esta función todavía no existe en Unicorn. La pantalla queda lista para cuando el motor la exponga.', 'This feature does not exist in Unicorn yet. The screen is ready for when the engine exposes it.')}</p>
  <span class="tag neutral">{app.t('No disponible todavía', 'Not available yet')}</span>
  <div class="grid" style="margin-top:22px;text-align:left">
    {#each ideas as [icon, es, en, pes, pen] (es)}
      <div class="glass card"><span class="tile-icon"><Icon name={icon} /></span><h3 style="margin-top:10px">{app.t(es, en)}</h3><p>{app.t(pes, pen)}</p></div>
    {/each}
  </div>
</div>
