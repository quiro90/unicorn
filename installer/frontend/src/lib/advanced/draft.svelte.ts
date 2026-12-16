// El borrador de Avanzado: lo que dice el catálogo de Rust, lo de la memoria de sesiones que no
// está en él, lo editado de cada uno y cómo se guarda. Vive con la vista: al salir se pierde.
import { SvelteMap } from 'svelte/reactivity'
import type { ManagerService, Setting } from '../../../bindings/github.com/quiro90/unicorn/installer'
import { errorText } from '../errors'
import { same, type Value } from './values'

// lo de la memoria de sesiones fuera del catálogo
export type SessionsValues = { interval: number; budget: number; whileAway: boolean }
export type SessionsField = keyof SessionsValues
type SessionsLimits = { intervals: number[]; budgetRange: { min: number; max: number } }

// AdvancedHost es lo que necesita de afuera: el servicio y los avisos.
export interface AdvancedHost {
  service: Pick<typeof ManagerService, 'AdvancedSettings' | 'SetAdvanced' | 'ResetAdvanced' | 'SessionsStatus' | 'SessionsSetInterval' | 'SessionsSetBudget' | 'SessionsSetWhileAway'>
  t: (es: string, en: string) => string
  say: (text: string, error?: boolean) => void
}

export class AdvancedDraft {
  #host: AdvancedHost
  // cómo guarda Go cada campo de sesiones (el intervalo reprograma la tarea; el tope y la opción
  // escriben [sessions]), en el orden en que se guardan
  #saveField: { [K in SessionsField]: (v: SessionsValues[K]) => Promise<unknown> }
  items = $state<Setting[] | null>(null)
  loadError = $state('')
  saving = $state(false)
  // se ve siempre, pero solo se edita con la memoria de sesiones activa; null si no se pudo leer
  sessions = $state<({ enabled: boolean } & SessionsValues & SessionsLimits) | null>(null)
  // lo editado sin guardar, por clave
  #edited = new SvelteMap<string, Value>()
  #editedSessions = $state<Partial<SessionsValues>>({})
  #pending = $derived.by(() => [...this.#edited].filter(([k, v]) => !same(v, this.items?.find((s) => s.key === k)?.value)))
  // los campos de sesiones con un borrador distinto de lo guardado
  #pendingSessions = $derived.by(() => (Object.keys(this.#saveField) as SessionsField[])
    .filter((k) => this.#editedSessions[k] !== undefined && this.#editedSessions[k] !== this.sessions?.[k]))
  changes = $derived(this.#pending.length + this.#pendingSessions.length)

  constructor(host: AdvancedHost) {
    this.#host = host
    this.#saveField = {
      interval: (v) => host.service.SessionsSetInterval(v),
      budget: (v) => host.service.SessionsSetBudget(v),
      whileAway: (v) => host.service.SessionsSetWhileAway(v),
    }
  }

  // load relee el catálogo; lo editado sin guardar queda.
  async load() {
    try {
      this.items = await this.#host.service.AdvancedSettings()
      this.loadError = ''
    } catch (err) {
      this.loadError = errorText(err)
    }
  }

  async loadSessions() {
    try {
      const s = await this.#host.service.SessionsStatus()
      this.sessions = {
        enabled: !!s.enabled, interval: s.interval, budget: s.budget_mb, whileAway: s.while_away,
        intervals: s.intervals ?? [], budgetRange: { min: s.budget_min, max: s.budget_max },
      }
    } catch {
      this.sessions = null
    }
  }

  value(s: Setting): Value {
    return this.#edited.get(s.key) ?? (s.value as Value)
  }

  set(s: Setting, v: Value) {
    this.#edited.set(s.key, v)
  }

  // drop descarta lo editado de una clave.
  drop(key: string) {
    this.#edited.delete(key)
  }

  // reset vuelve esas claves a su valor por defecto y descarta lo que tuvieran editado; sin claves,
  // todas las del catálogo. Si Go lo rechaza no cambia nada.
  async reset(keys: string[]) {
    await this.#host.service.ResetAdvanced(keys)
    if (keys.length) keys.forEach((key) => this.drop(key))
    else this.#edited.clear()
    await this.load()
  }

  // sessionsValue es el borrador de un campo de sesiones o, si no hay, lo guardado.
  sessionsValue<K extends SessionsField>(key: K): SessionsValues[K] | undefined {
    return this.#editedSessions[key] ?? this.sessions?.[key]
  }

  setSessions<K extends SessionsField>(key: K, v: SessionsValues[K]) {
    this.#editedSessions[key] = v
  }

  discard() {
    this.#edited.clear()
    this.#editedSessions = {}
  }

  // save devuelve si quedó todo guardado: el aviso de cambios sin guardar sigue solo en ese caso.
  // Cada parte se guarda por su lado, de a una; si una falla, lo demás queda guardado y se avisa cuál.
  async save(): Promise<boolean> {
    if (this.changes === 0) return true
    if (this.saving) return false
    this.saving = true
    const failed: string[] = []
    const part = async (what: () => Promise<unknown>, done: () => void) => {
      try {
        await what()
        done()
      } catch (err) {
        failed.push(errorText(err))
      }
    }
    const pending = this.#pending
    if (pending.length) await part(() => this.#host.service.SetAdvanced(Object.fromEntries(pending)), () => this.#saved(pending))
    for (const key of [...this.#pendingSessions]) {
      await part(() => this.#saveSessions(key), () => (this.#editedSessions[key] = undefined))
    }
    await this.loadSessions()
    this.saving = false
    const { t, say } = this.#host
    if (failed.length) say(failed.join(' · '), true)
    else say(t('Guardado', 'Saved'))
    return failed.length === 0
  }

  // #saved anota lo que Rust aceptó, sin releer el catálogo: es lo que quedó en el archivo. Lo que se
  // volvió a editar mientras se guardaba sigue pendiente.
  #saved(values: [string, Value][]) {
    for (const [key, v] of values) {
      const setting = this.items?.find((s) => s.key === key)
      if (setting) setting.value = v
      if (same(this.#edited.get(key), v)) this.drop(key)
    }
  }

  #saveSessions<K extends SessionsField>(key: K) {
    return this.#saveField[key](this.#editedSessions[key] as SessionsValues[K])
  }
}
