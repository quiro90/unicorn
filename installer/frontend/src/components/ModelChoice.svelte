<script lang="ts">
  // Los modelos locales de la memoria de sesiones, con el que conviene en este equipo y por qué.
  // La recomendación no bloquea: se puede elegir cualquiera.
  import { app, fmt } from '../lib/app.svelte'
  import type { PlanModel, Recommendation } from '../../bindings/github.com/quiro90/unicorn/installer'

  let { models, recommended, value = $bindable() }: { models: PlanModel[]; recommended: Recommendation; value: string } = $props()

  // los motivos de hardware.go
  const reasons: Record<string, (gb: number) => [string, string]> = {
    no_gpu: () => ['sin GPU dedicada detectada', 'no dedicated GPU detected'],
    cpu: () => ['este equipo lo corre con el procesador', 'this machine runs it on the CPU'],
    small_gpu: (gb) => [`GPU con ${gb} GB`, `GPU with ${gb} GB`],
    low_ram: () => ['poca memoria RAM', 'not enough RAM'],
    gpu: (gb) => [`GPU con ${gb} GB`, `GPU with ${gb} GB`],
    unified: (gb) => [`${gb} GB de memoria unificada`, `${gb} GB of unified memory`],
    low_memory: (gb) => [`${gb} GB de memoria unificada`, `${gb} GB of unified memory`],
  }
  const why = $derived(reasons[recommended.reason]?.(recommended.gb))
  const heaviest = $derived(models.reduce((max, m) => Math.max(max, m.memory_gb), 0))
</script>

<div class="list">
  {#each models as m (m.name)}
    {@const isRecommended = m.name === recommended.model}
    <label class="listrow choice">
      <input type="radio" name="model" value={m.name} bind:group={value} />
      <div class="body">
        <h3>{m.title}
          {#if isRecommended}<span class="tag">{app.t('Recomendado para este equipo', 'Recommended for this machine')}</span>{/if}
          {#if m.in_use && app.state?.sessionsOn}<span class="tag neutral">{app.t('En uso', 'In use')}</span>{/if}</h3>
        <p>{m.present ? app.t('Ya descargado', 'Already downloaded') : `${app.t('Descarga', 'Download')}: ${fmt.mb(m.size)}`} · {app.t(`unos ${m.memory_gb} GB de memoria en uso`, `about ${m.memory_gb} GB of memory in use`)}{isRecommended && why ? ` · ${app.t(...why)}` : ''}</p>
        {#if m.memory_gb === heaviest && models.length > 1}
          <p>{app.t('Mejor calidad esperada. Usa más memoria y puede tardar mucho más.', 'Better quality expected. It uses more memory and may take much longer.')}</p>
        {/if}
      </div>
    </label>
  {/each}
</div>

<style>
  .choice { cursor: pointer }
  .choice .tag { margin-left: 6px }
</style>
