<script lang="ts">
  // Lo que la persona tiene que hacer en cada agente al terminar una instalación o un Aplicar:
  // la nota del cliente (aprobar los hooks, reiniciar) o el bloque de hooks para agregar a mano.
  import { Clipboard } from '@wailsio/runtime'
  import type { NextStep } from '../../bindings/github.com/quiro90/unicorn/installer'
  import { app } from '../lib/app.svelte'
  import { errorText } from '../lib/errors'
  import Icon from './Icon.svelte'

  let { steps }: { steps: NextStep[] } = $props()

  async function copy(text: string) {
    try {
      await Clipboard.SetText(text)
      app.say(app.t('Bloque copiado.', 'Block copied.'))
    } catch (err) {
      app.say(errorText(err), true)
    }
  }
</script>

{#if steps.length}
  <section class="next" aria-label={app.t('Próximos pasos', 'Next steps')}>
    <h3>{app.t('Próximos pasos', 'Next steps')}</h3>
    {#each steps as step, i (i)}
      <div class="notice" class:error={step.kind === 'manual'}>
        <Icon name={step.kind === 'manual' ? 'info' : 'check'} />
        <div class="body">
          <b>{step.client}</b> · {step.text}
          {#if step.kind === 'manual'}
            <p class="mono">{step.file}</p>
            <pre class="log mono">{step.snippet}</pre>
            <button type="button" class="btn" onclick={() => copy(step.snippet)}>{app.t('Copiar', 'Copy')}</button>
          {/if}
        </div>
      </div>
    {/each}
  </section>
{/if}

<style>
  .next { margin-top: 16px }
  .next h3 { margin: 0 0 8px }
  .body { display: grid; gap: 6px; min-width: 0 }
  .body p { margin: 0 }
  pre { margin: 0; min-height: 0; max-height: 200px }
  .notice { align-items: flex-start }
</style>
