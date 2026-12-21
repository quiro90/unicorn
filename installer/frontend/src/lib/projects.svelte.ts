// Los proyectos marcados de una lista con filtro (Memorias): qué se ve, qué está marcado y a
// cuáles les toca cada acción. Filtrar no desmarca, así se juntan proyectos de varias búsquedas.
import { SvelteSet } from 'svelte/reactivity'
import { matches } from './filter'

export interface Project {
  root: string
  excluded: boolean
}

export class ProjectSelection<P extends Project> {
  query = $state('')
  #projects: () => P[]
  #roots = new SvelteSet<string>()

  constructor(projects: () => P[]) {
    this.#projects = projects
  }

  get visible(): P[] {
    return this.#projects().filter((p) => matches(p.root, this.query))
  }

  // marked sale de la lista actual: un proyecto que ya no está no cuenta
  get marked(): P[] {
    return this.#projects().filter((p) => this.#roots.has(p.root))
  }

  // including: todo lo marcado está excluido, así que lo que queda por hacer es incluirlo
  get including(): boolean {
    const marked = this.marked
    return marked.length > 0 && marked.every((p) => p.excluded)
  }

  // switchable son los que cambian al excluir (o incluir): en una mezcla, los que faltan excluir
  get switchable(): P[] {
    const { marked, including } = this
    return marked.filter((p) => p.excluded === including)
  }

  get allVisible(): boolean {
    const visible = this.visible
    return visible.length > 0 && visible.every((p) => this.has(p.root))
  }

  has(root: string): boolean {
    return this.#roots.has(root)
  }

  toggle(root: string) {
    if (!this.#roots.delete(root)) this.#roots.add(root)
  }

  // toggleVisible marca todo lo filtrado o, si ya lo estaba, lo desmarca; lo oculto no cambia
  toggleVisible() {
    const unmark = this.allVisible
    for (const { root } of this.visible) {
      if (unmark) this.#roots.delete(root)
      else this.#roots.add(root)
    }
  }

  clear() {
    this.#roots.clear()
  }
}
