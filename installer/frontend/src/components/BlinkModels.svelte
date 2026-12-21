<script lang="ts">
  // Los modelos Blink del catálogo: estado, carpeta e integridad. Son requeridos: se revisan, no
  // se borran. Revisar comprueba el SHA-256 y descarga lo que falte o no coincida.
  import { app, fmt } from '../lib/app.svelte'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { ModelInfo } from '../../bindings/github.com/quiro90/unicorn/installer'
  import { attempt, verifyModels } from '../lib/actions'
  import Note from './Note.svelte'
  import Icon from './Icon.svelte'
  import OperationInline from './OperationInline.svelte'

  let models = $state<ModelInfo[]>([])
  const purpose: Record<string, [string, string]> = {
    'blink-code-16m': ['Código', 'Code'],
    'blink-multilingual-64m': ['Texto y documentos, multilingüe', 'Text and documents, multilingual'],
  }

  async function refresh() {
    await attempt(async () => { models = (await ManagerService.Diagnostics()).models ?? [] })
  }
  $effect(() => { refresh() })

  async function verify() {
    await verifyModels()
    await refresh()
  }
</script>

<div class="head">
  <Note>{app.t('Revisar comprueba el SHA-256 de los Blink contra la revisión fija del catálogo y descarga lo que falte o no coincida.', 'Check verifies the Blink SHA-256 against the pinned catalog revision and downloads what is missing or wrong.')}</Note>
  <button type="button" class="btn" disabled={app.busy} onclick={verify}><Icon name="refresh" />{app.t('Revisar modelos', 'Check models')}</button>
</div>
<OperationInline place="advanced" />
<div class="grid two">
  {#each models as m (m.name)}
    <div class="glass card">
      <div class="chart-head"><span class="tile-icon"><Icon name="database" /></span>
        <span class="tags">
          <span class="tag neutral">{app.t('Requerido', 'Required')}</span>
          <span class="tag" class:warn={!m.present}>{m.present ? app.t('Descargado', 'Downloaded') : app.t('Falta o incompleto', 'Missing or incomplete')}</span>
        </span></div>
      <h2>{m.name}</h2>
      <p>{app.t(...(purpose[m.name] ?? ['', '']))} · {fmt.mb(m.bytes)} · {m.license}</p>
      <div class="list details">
        <div class="listrow"><div class="body"><h3>{app.t('Carpeta', 'Folder')}</h3><p class="mono">{m.dir}</p></div></div>
        <div class="listrow"><div class="body"><h3>{app.t('Integridad', 'Integrity')}</h3><p>SHA-256 · {app.t('revisión fija de Hugging Face', 'pinned Hugging Face revision')}</p></div></div>
      </div>
    </div>
  {/each}
</div>

<style>
  .head { display: flex; gap: 12px; align-items: flex-start }
  .head :global(.note) { flex: 1 }
  .chart-head + h2 { margin-top: 12px }
  .details { margin-top: 8px }
  .tags { display: flex; gap: 6px }
</style>
