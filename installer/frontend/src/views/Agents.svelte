<script lang="ts">
  import { app } from '../lib/app.svelte'
  import { applyDraft } from '../lib/actions'
  import Heading from './Heading.svelte'
  import AgentCards from '../components/AgentCards.svelte'
  import Note from '../components/Note.svelte'
  import Icon from '../components/Icon.svelte'
</script>

<Heading eyebrow={app.t('Integraciones', 'Integrations')} title={app.t('Agentes', 'Agents')}
  text={app.t('Elegí los agentes y perfiles en los que Unicorn está disponible. Lo que desmarques se quita al aplicar.', 'Choose the agents and profiles where Unicorn is available. What you uncheck is removed on apply.')}>
  {#snippet action()}
    <div class="top-actions">
      {#if app.draftDirty}<small role="status">{app.t('Cambios pendientes de aplicar', 'Unapplied changes')}</small>{/if}
      <button type="button" class="btn primary" onclick={applyDraft}><Icon name="check" />{app.t('Aplicar cambios', 'Apply changes')}</button>
    </div>
  {/snippet}
</Heading>
<Note>{app.t('Los hooks dependen del agente: Codex pide aprobarlos con /hooks y Qoder necesita reiniciar el IDE. Sin carpeta de skills documentada, se omite la skill.', 'Hooks depend on the agent: Codex asks to approve them with /hooks and Qoder needs an IDE restart. Without a documented skills folder, the skill is skipped.')}</Note>
<AgentCards />
