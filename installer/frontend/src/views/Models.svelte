<script lang="ts">
  import { app, fmt } from '../lib/app.svelte'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { Diagnostics } from '../../bindings/github.com/quiro90/unicorn/installer'
  import { verifyModels } from '../lib/actions'
  import Heading from './Heading.svelte'
  import Note from '../components/Note.svelte'
  import Icon from '../components/Icon.svelte'

  let diag = $state<Diagnostics | null>(null)
  const refresh = () => ManagerService.Diagnostics().then((d) => (diag = d))
  $effect(() => { refresh() })
  const purpose: Record<string, [string, string]> = {
    'blink-code-16m': ['Código', 'Code'],
    'blink-multilingual-64m': ['Texto, documentos y web, multilingüe', 'Text, docs and web, multilingual'],
  }

  async function verify() {
    await verifyModels()
    refresh()
  }
</script>

<Heading eyebrow={app.t('Motor semántico', 'Semantic engine')} title={app.t('Modelos', 'Models')}
  text={app.t('Los dos modelos Blink que usa Unicorn, siempre activos y locales.', 'The two Blink models Unicorn uses, always on and local.')}>
  {#snippet action()}<button type="button" class="btn" onclick={verify}><Icon name="refresh" />{app.t('Revisar modelos', 'Check models')}</button>{/snippet}
</Heading>
<Note>{app.t('Revisar comprueba el SHA-256 de cada archivo contra la revisión fija del catálogo y descarga lo que falte o no coincida.', 'Check verifies each file SHA-256 against the pinned catalog revision and downloads what is missing or wrong.')}</Note>
<div class="grid two">
  {#each diag?.models ?? [] as m (m.name)}
    <div class="glass card">
      <div class="chart-head"><span class="tile-icon"><Icon name="database" /></span>
        <span class="tag" class:warn={!m.present}>{m.present ? app.t('Descargado', 'Downloaded') : app.t('Falta o incompleto', 'Missing or incomplete')}</span></div>
      <h2 style="margin-top:12px">{m.name}</h2>
      <p>{app.t(...(purpose[m.name] ?? ['', '']))} · {fmt.mb(m.bytes)} · {m.license}</p>
      <div class="list" style="margin-top:8px">
        <div class="listrow"><div class="body"><h3>{app.t('Carpeta', 'Folder')}</h3><p class="mono">{m.dir}</p></div></div>
        <div class="listrow"><div class="body"><h3>{app.t('Integridad', 'Integrity')}</h3><p>SHA-256 · {app.t('revisión fija de Hugging Face', 'pinned Hugging Face revision')}</p></div></div>
      </div>
    </div>
  {/each}
</div>
