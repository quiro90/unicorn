// Un cambio que se ve enseguida y se guarda unos segundos después, con Deshacer mientras tanto.
// Uno a la vez: mientras espera o se guarda, `active` bloquea otras ediciones. El temporizador
// es propio y no el del aviso: si otro aviso tapa el de Deshacer, el cambio se guarda igual.
// No sabe qué se guarda: quien lo usa da `commit` (escribir) y `revert` (volver a lo anterior).
import { errorText } from './errors'
import type { ToastAction } from './app.svelte'

export const UNDO_MS = 5000

export interface Change {
  // el aviso, por ejemplo «Cambio guardado»
  text: string
  commit: () => Promise<unknown>
  revert: () => void
}

// PendingHost es lo que necesita de la app: avisar, traducir y sacar el aviso al deshacer.
export interface PendingHost {
  t: (es: string, en: string) => string
  say: (text: string, error?: boolean, action?: ToastAction, ms?: number) => void
  dismiss: () => void
}

export class Pending {
  active = $state(false)
  #host: PendingHost
  #change: Change | null = null
  #timer: ReturnType<typeof setTimeout> | undefined
  // el guardado que ya empezó: un flush posterior (el cierre de la app) lo espera
  #saving: Promise<boolean> | null = null

  constructor(host: PendingHost) {
    this.#host = host
  }

  // schedule devuelve false si ya hay un cambio en curso: la vista no debería permitirlo
  schedule(change: Change): boolean {
    if (this.active) return false
    this.#change = change
    this.active = true
    this.#timer = setTimeout(() => this.flush(), UNDO_MS)
    this.#host.say(change.text, false, { label: this.#host.t('Deshacer', 'Undo'), run: () => this.undo() }, UNDO_MS)
    return true
  }

  undo() {
    const change = this.#take()
    if (!change) return
    change.revert()
    this.active = false
    this.#host.dismiss()
  }

  // flush guarda ya lo pendiente (al vencer el tiempo o al cerrar la app) y dice si quedó guardado;
  // si falla, vuelve atrás y avisa. Sin nada pendiente, espera el guardado que ya esté en curso.
  flush(): Promise<boolean> {
    const change = this.#take()
    if (!change) return this.#saving ?? Promise.resolve(true)
    this.#saving = this.#save(change)
    return this.#saving
  }

  async #save(change: Change): Promise<boolean> {
    try {
      await change.commit()
      return true
    } catch (err) {
      change.revert()
      this.#host.say(errorText(err), true)
      return false
    } finally {
      this.active = false
      this.#saving = null
    }
  }

  #take(): Change | null {
    clearTimeout(this.#timer)
    const change = this.#change
    this.#change = null
    return change
  }
}
