// Poller mira algo que corre aparte (una exploración, una corrida de sesiones) cada ms mientras
// siga corriendo, y deja de mirar cuando termina.
export class Poller {
  #timer: ReturnType<typeof setInterval> | undefined

  constructor(private tick: () => void, private ms: number) {}

  // keep arranca o corta según running; devuelve true justo cuando terminó (para recargar lo que
  // dependía de la corrida).
  keep(running: boolean): boolean {
    if (running && !this.#timer) this.#timer = setInterval(this.tick, this.ms)
    if (running || !this.#timer) return false
    this.stop()
    return true
  }

  stop() {
    clearInterval(this.#timer)
    this.#timer = undefined
  }
}
