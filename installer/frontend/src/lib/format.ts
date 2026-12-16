// Cómo se escriben números, tamaños, fechas y nombres cortos. No depende de la app: el idioma
// llega como función y se lee en cada llamada, así un cambio de idioma se ve enseguida.
import type { Lang, Operation } from './app.svelte'

export function formats(lang: () => Lang) {
  const locale = () => (lang() === 'en' ? 'en-US' : 'es-AR')
  return {
    num: (n: number) => n.toLocaleString(locale()),
    mb: (bytes: number) => `${Math.round(bytes / 1048576).toLocaleString(locale())} MB`,
    date: (secs: number) => (secs ? new Date(secs * 1000).toLocaleDateString(locale()) : '—'),
    ms: (ms: number) => (ms >= 1000 ? `${(ms / 1000).toFixed(1)} s` : `${ms} ms`),
  }
}

// percent es el avance de la operación en %, 0 si no informa un total.
export function percent(op: Operation | null): number {
  const p = op?.progress
  return p && p.total > 0 ? Math.min(100, Math.round((p.done * 100) / p.total)) : 0
}

// monogram son las dos letras de la ficha de un agente o proveedor ("Claude Code" → CC, "Codex" → CO).
export function monogram(name: string): string {
  const words = name.replace(/\(.*\)/, '').trim().split(/\s+/)
  return (words.length > 1 ? words[0][0] + words[1][0] : words[0].slice(0, 2)).toUpperCase()
}
