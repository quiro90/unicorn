import { onMount } from 'svelte'
import { app } from './app.svelte'

// Los motivos de una pausa, como los guarda unicorn-core sources/penalty.rs.
const reasons: Record<string, [string, string]> = {
  timeout: ['no respondió a tiempo', 'it did not answer in time'],
  busy: ['está saturada', 'it is busy'],
  failed: ['falló el pedido', 'the request failed'],
  too_large: ['el pedido era demasiado grande', 'the request was too large'],
}

// pauseText dice hasta cuándo no se usa una API y por qué.
export function pauseText(reason: string, until: number): string {
  const when = new Date(until * 1000).toLocaleString(app.lang)
  if (reason === 'quota') return app.t(`Sin cupo hasta ${when}`, `Out of quota until ${when}`)
  if (reason === 'invalid_key') return app.t('Clave rechazada: revisala', 'Key rejected: check it')
  const known = reasons[reason]
  return app.t(`En pausa hasta ${when}`, `Paused until ${when}`) + (known ? ` · ${app.t(...known)}` : '')
}

// PauseClock dice qué pausas siguen vigentes: el aviso se va solo al vencer. Se crea al iniciar un
// componente y vive lo que él.
export class PauseClock {
  private now = $state(Date.now())

  constructor() {
    onMount(() => {
      const timer = setInterval(() => (this.now = Date.now()), 1000)
      return () => clearInterval(timer)
    })
  }

  active(until: number): boolean {
    return until * 1000 > this.now
  }
}
