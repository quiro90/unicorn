<script lang="ts">
  // Avance y registro de la operación en curso (eventos manager:progress y manager:log).
  import { app } from '../lib/app.svelte'
  let log: HTMLDivElement | undefined = $state()
  const op = $derived(app.op)
  const percent = $derived(op?.progress && op.progress.total > 0 ? Math.min(100, Math.round((op.progress.done * 100) / op.progress.total)) : 0)

  $effect(() => {
    void op?.log.length
    if (log) log.scrollTop = log.scrollHeight
  })
</script>

{#if op}
  {#if !op.error}
    <div class="progress-track" role="progressbar" aria-label={op.progress?.label ?? op.title} aria-valuemin={0} aria-valuemax={100}
      aria-valuenow={op.running ? (op.progress ? percent : undefined) : 100}>
      <div class="progress-fill" class:busy={op.running && !op.progress} style="width:{op.running ? percent : 100}%"></div>
    </div>
    {#if op.running && op.progress}<small>{op.progress.label} · {percent}%</small>{/if}
  {/if}
  <div class="log mono" bind:this={log} aria-live="polite">
    {#each op.log as line, i (i)}<div class={line.level}>{line.level === 'warn' ? '! ' : '✓ '}{line.message}</div>{/each}
    {#if op.running}<div>…</div>{/if}
  </div>
  {#if op.error}<div class="notice error" style="margin:12px 0 0" role="alert">{op.error}</div>{/if}
{/if}
