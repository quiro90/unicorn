// La versión nueva que ofrece la barra de título: el primer clic la descarga y la verifica, el
// segundo abre ese Manager y cierra esta ventana. Go elige la versión y guarda las rutas.
import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
import type { ProgressEvent, State } from '../../bindings/github.com/quiro90/unicorn/installer'
import { errorText } from './errors'
import type { Leaving, Operation, ToastAction } from './app.svelte'
import type { Pending } from './pending.svelte'

export type ReleasePhase = 'available' | 'download' | 'prepare' | 'ready' | 'open'

// ReleaseHost es lo que necesita de la app: el estado, las guardas de cierre y los avisos.
export interface ReleaseHost {
  state: State | null
  setup: boolean
  uninstalled: boolean
  op: Operation | null
  leaving: Leaving | null
  unsaved: boolean
  pending: Pending
  t: (es: string, en: string) => string
  say: (text: string, error?: boolean, action?: ToastAction, ms?: number) => void
  dismiss: () => void
  closeNow: () => Promise<void>
}

export class Release {
  #host: ReleaseHost
  tag = $state('')
  phase = $state<ReleasePhase>('available')
  percent = $state(0)
  visible = $derived.by(() => this.#shown())
  // busy: mientras descarga, verifica o abre, no se cierra la ventana ni empieza otra operación
  busy = $derived(this.phase === 'download' || this.phase === 'prepare' || this.phase === 'open')

  constructor(host: ReleaseHost) {
    this.#host = host
  }

  async check() {
    const host = this.#host
    if (!host.state?.installed || host.state.foreign || host.state.managerVersion === 'dev') return
    try {
      const tag = await ManagerService.CheckRelease()
      if (!host.uninstalled && host.state?.installed) this.tag = tag
    } catch { /* Sin conexión, se vuelve a consultar al abrir el Manager. */ }
  }

  async click() {
    if (this.#host.op?.running || this.#host.leaving) return
    if (this.phase === 'ready') await this.#requestOpen()
    else if (this.phase === 'available') await this.#download()
  }

  // open lanza la copia preparada; también lo llama el aviso de cambios sin guardar al aceptar
  async open() {
    const host = this.#host
    host.leaving = null
    this.phase = 'open'
    try {
      if (await ManagerService.OpenRelease()) await host.closeNow()
      else {
        this.phase = 'available'
        this.#error(host.t('La copia descargada cambió o se eliminó. Volvé a descargarla.', 'The downloaded copy changed or was removed. Download it again.'))
      }
    } catch (err) {
      this.phase = 'ready'
      this.#error(host.t('No se pudo abrir la actualización. ', 'Could not open the update. ') + errorText(err))
    }
  }

  // progress: al llegar al total falta comprobar y extraer, que la barra muestra como «preparando»
  progress(ev: ProgressEvent) {
    if (this.phase !== 'download') return
    this.percent = Math.min(100, Math.floor(100 * ev.done / ev.total))
    if (ev.done >= ev.total) this.phase = 'prepare'
  }

  // #shown: solo la copia instalada, fuera del asistente y mientras siga instalada
  #shown(): boolean {
    const host = this.#host
    return !!this.tag && !!host.state?.installed && !host.state.foreign && !host.setup && !host.uninstalled
  }

  async #requestOpen() {
    const host = this.#host
    this.phase = 'open'
    try {
      if (!(await host.pending.flush())) return
      if (host.unsaved) host.leaving = { close: true, release: true }
      else await this.open()
    } finally {
      if (this.phase === 'open') this.phase = 'ready'
    }
  }

  async #download() {
    this.phase = 'download'
    this.percent = 0
    try {
      await ManagerService.DownloadRelease()
      this.phase = 'ready'
    } catch (err) {
      this.phase = 'available'
      this.#error(this.#host.t('No se pudo descargar la actualización. ', 'Could not download the update. ') + errorText(err))
    }
  }

  #error(message: string) {
    const host = this.#host
    host.say(message, true, { label: host.t('Reintentar', 'Retry'), run: () => {
      host.dismiss()
      if (this.visible) void this.click()
    } }, 8000)
  }
}
