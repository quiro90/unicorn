// Nombres para mostrar de un llama-server: aceleración, origen y la línea corta del motor en uso
// (Instalados, Memorias › Sesiones y Resumen la comparten).
import { app } from './app.svelte'
import type { LlamaServer } from '../../bindings/github.com/quiro90/unicorn/installer'

export function accelName(accel: string): string {
  const names: Record<string, string> = { vulkan: 'Vulkan', cpu: 'CPU', metal: 'Metal' }
  return names[accel] ?? app.t('aceleración desconocida', 'unknown acceleration')
}

export function originName(origin: string): string {
  const names: Record<string, [string, string]> = {
    unicorn: ['instalado por Unicorn', 'installed by Unicorn'], path: ['en el PATH', 'on PATH'],
    winget: ['winget', 'winget'], homebrew: ['Homebrew', 'Homebrew'], custom: ['elegido a mano', 'chosen by hand'],
  }
  return app.t(...(names[origin] ?? [origin, origin]))
}

// engineLabel: «llama-server b12999 · Vulkan» (sin build ni aceleración si no se conocen).
export function engineLabel(s: LlamaServer): string {
  return ['llama-server' + (s.build ? ` b${s.build}` : ''), s.accel ? accelName(s.accel) : ''].filter(Boolean).join(' · ')
}
