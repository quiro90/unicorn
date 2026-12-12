import { app } from './app.svelte'

// Cada cuánto puede correr la memoria de sesiones, en minutos: los mismos que acepta Go
// (sessionIntervals en schedule.go).
export const SESSION_INTERVALS = [5, 15, 30, 60]

// engineNames es « · Groq 3, local 1», o nada si todo lo hizo el modelo local.
export function engineNames(engines: Record<string, number | undefined> | null | undefined): string {
  const rows = Object.entries(engines ?? {})
  if (!rows.some(([name]) => name !== 'local')) return ''
  return ` · ${rows.map(([name, blocks]) => `${name} ${blocks}`).join(', ')}`
}

// skipReason traduce por qué no se pudo usar el modelo local (unicorn-core sessions/engine.rs).
export function skipReason(reason: string): string {
  if (reason === 'low battery') return app.t('batería baja', 'low battery')
  if (reason === 'not enough free RAM') return app.t('poca memoria libre para el modelo local', 'not enough free memory for the local model')
  return reason
}
