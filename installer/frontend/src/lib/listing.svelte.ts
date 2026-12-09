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

  constructor(private fetch: Fetch<T>) {}

  async open(root: string) {
    this.project = root
    this.filter = ''
    this.offset = 0
    await this.load()
  }

  close() {
    this.project = ''
    this.data = null
  }

  async load() {
    await attempt(async () => {
      this.data = await this.fetch(this.project, this.filter, this.offset, PAGE)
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
