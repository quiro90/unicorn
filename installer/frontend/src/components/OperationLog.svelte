<script lang="ts">
  // Avance y registro de la operación en curso (eventos manager:progress y manager:log). Lo que
  // la vista suma debajo (notas, próximos pasos) va en children, dentro de la misma columna.
  import type { Snippet } from 'svelte'
  import { app } from '../lib/app.svelte'
  import { percent } from '../lib/format'
  let { children }: { children?: Snippet } = $props()
  let log: HTMLDivElement | undefined = $state()
  const op = $derived(app.op)
  const percentDone = $derived(percent(op))

  $effect(() => {
    void op?.log.length
    if (log) log.scrollTop = log.scrollHeight
  })
</script>

{#if op}
  <div class="operation">
    {#if !op.error}
      <div class="progress-track" role="progressbar" aria-label={op.progress?.label ?? op.title} aria-valuemin={0} aria-valuemax={100}
        aria-valuenow={op.running ? (op.progress ? percentDone : undefined) : 100}>
        <div class="progress-fill" class:busy={op.running && !op.progress} style="width:{op.running ? percentDone : 100}%"></div>
      </div>
      {#if op.running && op.progress}<small>{op.progress.label} · {percentDone}%</small>{/if}
    {/if}
    <div class="log mono" bind:this={log} aria-live="polite">
      {#each op.log as line, i (i)}<div class={line.level}>{line.level === 'warn' ? '! ' : '✓ '}{line.message}</div>{/each}
      {#if op.running}<div>…</div>{/if}
    </div>
    {#if op.error}<div class="notice error" role="alert">{op.error}</div>{/if}
    {@render children?.()}
  </div>
{/if}
