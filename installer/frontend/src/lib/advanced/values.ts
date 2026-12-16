// Los valores de Avanzado: de cómo se guardan a cómo se muestran, y qué se marca en rojo mientras
// se edita. Lo que se puede guardar lo decide Rust.
import type { Setting } from '../../../bindings/github.com/quiro90/unicorn/installer'
import { units } from './labels'

export type Value = number | string[]
type Translate = (es: string, en: string) => string

// los bytes se muestran en KB: 1048576 es más difícil de leer que 1024
export const shown = (s: Setting, v: number) => (s.unit === 'bytes' ? v / 1024 : v)
export const stored = (s: Setting, v: number) => (s.unit === 'bytes' ? Math.round(v * 1024) : v)

// los pesos tienen un rango corto con decimales: se leen mejor con deslizador que tecleados
export const slider = (s: Setting) => s.unit === 'weight'

// globs son los patrones de un texto, uno por línea, sin líneas vacías.
export const globs = (text: string) => text.split('\n').map((l) => l.trim()).filter(Boolean)

export function same(a: unknown, b: unknown): boolean {
  return JSON.stringify(a) === JSON.stringify(b)
}

export function outside(s: Setting, v: Value): boolean {
  if (Array.isArray(v)) return v.length > s.max
  return Number.isNaN(v) || v < s.min || v > s.max || (s.kind === 'int' && !Number.isInteger(v))
}

export const unit = (s: Setting, t: Translate) => t(...(units[s.unit] ?? ['', '']))

// tip es la clave con su rango y su valor por defecto.
export function tip(s: Setting, t: Translate): string {
  const range = s.kind === 'globs' ? `${t('hasta', 'up to')} ${s.max}` : `${shown(s, s.min)}–${shown(s, s.max)}`
  return `${s.key} · ${t('rango', 'range')} ${range} · ${t('por defecto', 'default')} ${written(s.default, s, t)}`
}

function written(v: unknown, s: Setting, t: Translate): string {
  return Array.isArray(v) ? v.join(', ') || '—' : `${shown(s, Number(v))} ${unit(s, t)}`.trim()
}

// groupsOf junta las claves seguidas del mismo grupo, en el orden en que vienen.
export function groupsOf(settings: Setting[]): [string, Setting[]][] {
  const out: [string, Setting[]][] = []
  for (const s of settings) {
    const last = out[out.length - 1]
    if (last && last[0] === s.group) last[1].push(s)
    else out.push([s.group, [s]])
  }
  return out
}
