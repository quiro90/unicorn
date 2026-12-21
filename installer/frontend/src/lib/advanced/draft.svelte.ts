// El borrador de Avanzado: lo que dice el catálogo de Rust, lo editado y cómo se guarda. Vive con
// la vista: al salir se pierde.
import { SvelteMap } from 'svelte/reactivity'
import type { ManagerService, Setting } from '../../../bindings/github.com/quiro90/unicorn/installer'
import { errorText } from '../errors'
import { same, type Value } from './values'

// AdvancedHost es lo que necesita de afuera: el servicio y los avisos.
export interface AdvancedHost {
  service: Pick<typeof ManagerService, 'AdvancedSettings' | 'SetAdvanced' | 'ResetAdvanced'>
  t: (es: string, en: string) => string
  say: (text: string, error?: boolean) => void
}

export class AdvancedDraft {
  #host: AdvancedHost
  items = $state<Setting[] | null>(null)
  loadError = $state('')
  saving = $state(false)
  // lo editado sin guardar, por clave
  #edited = new SvelteMap<string, Value>()
  #pending = $derived.by(() => [...this.#edited].filter(([k, v]) => !same(v, this.items?.find((s) => s.key === k)?.value)))
  changes = $derived(this.#pending.length)

  constructor(host: AdvancedHost) {
    this.#host = host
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

  discard() {
    this.#edited.clear()
  }

  // save devuelve si quedó todo guardado: el aviso de cambios sin guardar sigue solo en ese caso.
  // Rust valida todo junto: si rechaza un valor, no se guarda nada y se avisa por qué.
  async save(): Promise<boolean> {
    if (this.changes === 0) return true
    if (this.saving) return false
    this.saving = true
    const pending = this.#pending
    const { t, say } = this.#host
    try {
      await this.#host.service.SetAdvanced(Object.fromEntries(pending))
      this.#saved(pending)
      say(t('Guardado', 'Saved'))
      return true
    } catch (err) {
      say(errorText(err), true)
      return false
    } finally {
      this.saving = false
    }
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
}
