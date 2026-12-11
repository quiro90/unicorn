<script lang="ts">
  import { app } from '../lib/app.svelte'
  import Heading from './Heading.svelte'
  import AgentCards from '../components/AgentCards.svelte'
  import Note from '../components/Note.svelte'
  import ApplyBar from '../components/ApplyBar.svelte'
  import OperationInline from '../components/OperationInline.svelte'
</script>

<Heading eyebrow={app.t('Integraciones', 'Integrations')} title={app.t('Agentes', 'Agents')}
  text={app.t('Elegí los agentes y perfiles en los que Unicorn está disponible. Lo que desmarques se quita al aplicar.', 'Choose the agents and profiles where Unicorn is available. What you uncheck is removed on apply.')}>
  {#snippet action()}<ApplyBar section="agents" />{/snippet}
</Heading>
<OperationInline place="agents" />
{#if app.state?.keysError}<Note error>{app.state.keysError}. {app.t('Aplicar queda en espera hasta que responda.', 'Applying waits until it responds.')}</Note>{/if}
<Note>{app.t('Lo que cada agente necesita para leer el hook se ve en su tarjeta. Sin carpeta de skills documentada, se omite la skill.', 'What each agent needs to load the hook is shown on its card. Without a documented skills folder, the skill is skipped.')}</Note>
<AgentCards />
