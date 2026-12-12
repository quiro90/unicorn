// La propuesta de combinar notas repetidas (Sesiones › Procesar): el análisis, qué grupos se
// eligieron y cuándo dejó de valer. La comparten la tarjeta y la ventana de detalles, así hay una
// sola selección y un solo «Aplicar». Qué está repetido lo decide el núcleo.
import type { SessionsDuplicates, SessionsDuplicateGroup } from '../../bindings/github.com/quiro90/unicorn/installer'

// DuplicatesHost es lo que necesita de afuera: pedirle al servicio y avisar un error.
export interface DuplicatesHost {
  analyze: () => Promise<SessionsDuplicates>
  combine: (fingerprints: string[]) => Promise<number>
  fail: (err: unknown) => void
}

export interface DuplicateTopic {
  project: string
  topic: string
  groups: SessionsDuplicateGroup[]
}

export class Duplicates {
  working = $state<'analyzing' | 'combining' | null>(null)
  analysis = $state<SessionsDuplicates | null>(null)
  // una corrida cambió la memoria después del análisis: se puede mirar, no aplicar
  expired = $state(false)
  chosen = $state<string[]>([])
  #host: DuplicatesHost
  // lo que se pidió antes de descartar o vencer la propuesta responde tarde y no cuenta
  #request = 0

  constructor(host: DuplicatesHost) {
    this.#host = host
  }

  get groups(): SessionsDuplicateGroup[] {
    return this.analysis?.groups ?? []
  }

  get applicable(): boolean {
    return !this.working && !this.expired && this.chosen.length > 0
  }

  count(kind: string): number {
    return this.groups.filter((g) => g.kind === kind).length
  }

  // topics son los grupos de una categoría, juntos por proyecto y tema
  topics(kind: string): DuplicateTopic[] {
    const topics = new Map<string, DuplicateTopic>()
    for (const group of this.groups.filter((g) => g.kind === kind)) {
      const key = JSON.stringify([group.project, group.topic])
      const topic = topics.get(key) ?? { project: group.project, topic: group.topic, groups: [] }
      topic.groups.push(group)
      topics.set(key, topic)
    }
    return [...topics.values()].sort((a, b) => a.project.localeCompare(b.project) || a.topic.localeCompare(b.topic))
  }

  async analyze() {
    if (this.working) return
    this.discard()
    const request = this.#request
    this.working = 'analyzing'
    try {
      const analysis = await this.#host.analyze()
      if (request !== this.#request) return
      this.analysis = analysis
      this.chosen = this.groups.filter((g) => g.kind === 'verified').map((g) => g.fingerprint)
    } catch (err) {
      if (request === this.#request) this.#host.fail(err)
    } finally {
      if (request === this.#request) this.working = null
    }
  }

  // apply combina lo elegido; devuelve cuántas líneas se quitaron, o null si no se aplicó. Si
  // falla, la propuesta queda como estaba.
  async apply(): Promise<number | null> {
    if (!this.applicable) return null
    this.working = 'combining'
    try {
      const removed = await this.#host.combine([...this.chosen])
      this.discard()
      return removed
    } catch (err) {
      this.#host.fail(err)
      return null
    } finally {
      this.working = null
    }
  }

  toggle(fingerprint: string) {
    this.chosen = this.chosen.includes(fingerprint)
      ? this.chosen.filter((f) => f !== fingerprint)
      : [...this.chosen, fingerprint]
  }

  // expire: empezó una corrida. Un análisis en curso se abandona; combinar termina por su cuenta.
  expire() {
    this.#request++
    if (this.working === 'analyzing') this.working = null
    if (this.analysis) this.expired = true
  }

  discard() {
    this.#request++
    this.analysis = null
    this.expired = false
    this.chosen = []
  }
}
