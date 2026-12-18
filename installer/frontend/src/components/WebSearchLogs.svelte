<script lang="ts">
  // Últimas búsquedas y lecturas web (1 fila por proveedor invocado, sin respuestas ni claves).
  // Los datos salen de `unicorn apis --log` a través de Go y el tope se ajusta en Avanzado › Web.
  import { app, fmt } from '../lib/app.svelte'
  import { attempt } from '../lib/actions'
  import { errorText } from '../lib/errors'
  import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
  import type { WebSearchLog } from '../../bindings/github.com/quiro90/unicorn/installer'
  import ConfirmDialog, { type Confirmation } from './ConfirmDialog.svelte'
  import Icon from './Icon.svelte'
  import Note from './Note.svelte'

  let data = $state<WebSearchLog | null>(null)
  let loadError = $state('')
  let loading = $state(false)
  let confirm = $state<Confirmation | null>(null)

  const entries = $derived(data?.entries ?? [])
  const limit = $derived(data?.limit ?? 50)

  const builtInProviders: Record<string, [string, string]> = {
    direct: ['Lectura directa', 'Direct read'],
    ddg: ['DuckDuckGo', 'DuckDuckGo'],
    wikipedia: ['Wikipedia', 'Wikipedia'],
    stackoverflow: ['Stack Overflow', 'Stack Overflow'],
    hackernews: ['Hacker News', 'Hacker News'],
  }

  const errorReasons: Record<string, [string, string]> = {
    quota: ['Sin cupo', 'Out of quota'],
    busy: ['Saturado', 'Busy'],
    timeout: ['Tiempo agotado', 'Timed out'],
    invalid_key: ['Clave rechazada', 'Invalid key'],
    too_large: ['Muy grande', 'Too large'],
    blocked: ['Bloqueado', 'Blocked'],
    not_text: ['No es texto', 'Not text'],
    failed: ['Falló', 'Failed'],
  }

  async function refresh() {
    loading = true
    loadError = ''
    try {
      data = await ManagerService.WebSearchLogs()
    } catch (err) {
      loadError = errorText(err)
    } finally {
      loading = false
    }
  }

  $effect(() => {
    void refresh()
  })

  function providerLabel(name: string): string {
    const known = (app.state?.providers ?? []).find((p) => p.name === name)
    if (known) return known.label
    const builtIn = builtInProviders[name]
    return builtIn ? app.t(...builtIn) : name
  }

  function errorLabel(code: string): string {
    const known = errorReasons[code]
    if (known) return app.t(...known)
    if (code.startsWith('http_')) return `HTTP ${code.slice(5)}`
    return code
  }

  function formatTime(secs: number): string {
    if (!secs) return '—'
    const locale = app.lang === 'en' ? 'en-US' : 'es-AR'
    return new Date(secs * 1000).toLocaleString(locale, {
      day: '2-digit',
      month: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
    })
  }

  function fullTime(secs: number): string {
    if (!secs) return ''
    const locale = app.lang === 'en' ? 'en-US' : 'es-AR'
    return new Date(secs * 1000).toLocaleString(locale)
  }

  function askClear() {
    confirm = {
      title: app.t('¿Vaciar registros de búsquedas?', 'Clear search logs?'),
      text: app.t(
        'Se borran todas las filas guardadas del registro de búsquedas web. Los proveedores, claves y la caché no se tocan.',
        'All saved rows from the web search log will be removed. Providers, keys and cache are left alone.',
      ),
      label: app.t('Vaciar', 'Clear'),
      action: async () => {
        if (await attempt(() => ManagerService.ClearWebSearchLogs(), app.t('Registros vaciados', 'Logs cleared'))) {
          await refresh()
        }
      },
    }
  }
</script>

<div class="section-title">
  <div class="log-heading">
    <h2>{app.t('Últimas búsquedas', 'Recent searches')}</h2>
    {#if data}
      <span class="tag neutral">
        {limit === 0 ? app.t('Desactivado', 'Off') : `${entries.length} / ${limit}`}
      </span>
    {/if}
  </div>
  <div class="log-actions">
    <button type="button" class="btn small" disabled={loading} onclick={refresh}>
      <Icon name="refresh" />{app.t('Recargar', 'Reload')}
    </button>
    <button type="button" class="btn small danger" disabled={!entries.length || loading} onclick={askClear}>
      <Icon name="trash" />{app.t('Vaciar', 'Clear')}
    </button>
  </div>
</div>

{#if loadError}
  <Note error>{loadError}</Note>
{:else if data && limit === 0}
  <Note>
    {app.t('El registro de búsquedas está apagado (0 registros).', 'Search logging is turned off (0 entries).')}
    <button type="button" class="link" onclick={() => app.go('advanced', 'web')}>
      {app.t('Ajustar en Avanzado', 'Adjust in Advanced')}
    </button>
  </Note>
{:else}
  <div class="glass card log-card">
    {#if !data}
      <p>{app.t('Cargando registros…', 'Loading logs…')}</p>
    {:else if !entries.length}
      <p>
        {app.t('Todavía no hay búsquedas web registradas. Se anotan solas cuando un agente consulta la web con Unicorn.', 'No web searches recorded yet. They are logged automatically when an agent uses Unicorn on the web.')}
        <button type="button" class="link" onclick={() => app.go('advanced', 'web')}>
          {app.t('Ajustar límite en Avanzado', 'Adjust limit in Advanced')}
        </button>
      </p>
    {:else}
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>{app.t('Fecha', 'Date')}</th>
              <th>{app.t('Asistente', 'Assistant')}</th>
              <th>{app.t('Consulta', 'Query')}</th>
              <th>{app.t('Dirección', 'URL')}</th>
              <th>{app.t('Proveedor', 'Provider')}</th>
              <th>{app.t('Estado', 'Status')}</th>
              <th class="num">{app.t('Tiempo', 'Time')}</th>
              <th class="num" title={app.t('Caracteres devueltos', 'Characters returned')}>{app.t('Texto', 'Text')}</th>
            </tr>
          </thead>
          <tbody>
            {#each entries as row (row.id)}
              <tr>
                <td class="nowrap" title={fullTime(row.at)}>{formatTime(row.at)}</td>
                <td class="nowrap">{row.agent || '—'}</td>
                <td class="clip" title={row.query}>{row.query || '—'}</td>
                <td class="clip mono" title={row.url}>{row.url || '—'}</td>
                <td class="nowrap">{providerLabel(row.provider)}</td>
                <td class="nowrap">
                  {#if row.error}
                    <span class="tag warn" title={row.error}>{errorLabel(row.error)}</span>
                  {:else}
                    <span class="tag">OK</span>
                  {/if}
                </td>
                <td class="num nowrap">{fmt.ms(row.ms)}</td>
                <td class="num nowrap" title={row.chars > 0 ? `${fmt.num(row.chars)} ${app.t('caracteres', 'chars')}` : ''}>
                  {row.chars > 0 ? fmt.num(row.chars) : '—'}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  </div>
{/if}

<ConfirmDialog bind:request={confirm} />

<style>
  .log-heading { display: flex; align-items: center; gap: 8px }
  .log-actions { display: flex; gap: 8px }
  .log-card { padding: 16px 21px }
  .table-wrap { overflow-x: auto }
  .nowrap { white-space: nowrap }
  .clip { max-width: 240px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis }
</style>
