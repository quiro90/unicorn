// ProjectListing es la lista paginada de un proyecto en un diálogo (Memorias › Controlar y
// Sesiones › Temas): qué proyecto está abierto, el filtro con espera mientras se escribe y la
// página. Quién la trae (fetch) y qué se muestra lo decide la vista.
import { attempt } from './actions'

export const PAGE = 25

type Fetch<T> = (project: string, filter: string, offset: number, limit: number) => Promise<T>

export class ProjectListing<T extends { total: number }> {
  project = $state('')
  filter = $state('')
  offset = $state(0)
  data = $state<T | null>(null)
  #typing: ReturnType<typeof setTimeout> | undefined
  // el último pedido: la respuesta de uno anterior no se muestra, sería de otro proyecto o filtro
  #request = 0

  constructor(private fetch: Fetch<T>) {}

  async open(root: string) {
    this.close()
    this.project = root
    this.filter = ''
    this.offset = 0
    await this.load()
  }

  // close también olvida la búsqueda en espera y lo que esté por llegar
  close() {
    clearTimeout(this.#typing)
    this.#request++
    this.project = ''
    this.data = null
  }

  async load() {
    if (!this.project) return
    const request = ++this.#request
    await attempt(async () => {
      try {
        const data = await this.fetch(this.project, this.filter, this.offset, PAGE)
        if (request === this.#request) this.data = data
      } catch (err) {
        if (request === this.#request) throw err
      }
    })
  }

  // search espera a que se deje de escribir: cada tecla no pide una página nueva
  search(value: string) {
    this.filter = value
    this.offset = 0
    clearTimeout(this.#typing)
    this.#typing = setTimeout(() => this.load(), 200)
  }

  page(delta: number) {
    this.offset = Math.max(0, this.offset + delta * PAGE)
    this.load()
  }
}
