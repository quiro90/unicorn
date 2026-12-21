// Controlador del carrusel de Resumen: alterna cada 5 s, se pausa al pasar el mouse o enfocar,
// respeta movimiento reducido y reinicia el contador al elegir manualmente.
export interface CarouselTimer {
  set: (fn: () => void, ms: number) => unknown
  clear: (id: unknown) => void
}

const defaultTimer: CarouselTimer = {
  set: (fn, ms) => setTimeout(fn, ms),
  clear: (id) => clearTimeout(id as ReturnType<typeof setTimeout>),
}

export class Carousel {
  index = $state(0)
  #count: number
  #intervalMs: number
  #timer: CarouselTimer
  #handle: unknown = null
  #running = false
  #hovered = false
  #focused = false
  #reducedMotion = false

  constructor(count: number, intervalMs = 5000, timer: CarouselTimer = defaultTimer) {
    this.#count = Math.max(1, count)
    this.#intervalMs = intervalMs
    this.#timer = timer
  }

  get paused(): boolean {
    return this.#hovered || this.#focused
  }

  start(reducedMotion = false) {
    this.#running = true
    this.#reducedMotion = reducedMotion
    this.#schedule()
  }

  stop() {
    this.#running = false
    this.#clear()
  }

  setReducedMotion(reduced: boolean) {
    this.#reducedMotion = reduced
    if (reduced) this.#clear()
    else this.#schedule()
  }

  setHover(active: boolean) {
    if (this.#hovered === active) return
    this.#hovered = active
    if (this.paused) this.#clear()
    else this.#schedule()
  }

  setFocus(active: boolean) {
    if (this.#focused === active) return
    this.#focused = active
    if (this.paused) this.#clear()
    else this.#schedule()
  }

  select(next: number) {
    if (next < 0 || next >= this.#count) return
    this.index = next
    this.#schedule()
  }

  #advance() {
    this.#handle = null
    if (!this.#running || this.paused || this.#reducedMotion || this.#count <= 1) return
    this.index = (this.index + 1) % this.#count
    this.#schedule()
  }

  #schedule() {
    this.#clear()
    if (!this.#running || this.paused || this.#reducedMotion || this.#count <= 1) return
    this.#handle = this.#timer.set(() => this.#advance(), this.#intervalMs)
  }

  #clear() {
    if (this.#handle === null) return
    this.#timer.clear(this.#handle)
    this.#handle = null
  }
}
