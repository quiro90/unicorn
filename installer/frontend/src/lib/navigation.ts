// Las páginas del administrador, en el orden de la barra lateral (y de Ctrl+1…8), con su ícono y
// su nombre en español e inglés. Qué componente muestra cada una lo sabe App.svelte.
import type { IconName } from './icons'

type Section = { icon: IconName; label: [string, string] }

const all = {
  home: { icon: 'home', label: ['Resumen', 'Overview'] },
  agents: { icon: 'bot', label: ['Agentes', 'Agents'] },
  api: { icon: 'key', label: ['Servicios API', 'API services'] },
  stats: { icon: 'chart', label: ['Estadísticas', 'Statistics'] },
  memory: { icon: 'brain', label: ['Memorias', 'Memories'] },
  installed: { icon: 'database', label: ['Instalados', 'Installed'] },
  settings: { icon: 'settings', label: ['Configuración', 'Settings'] },
  advanced: { icon: 'sliders', label: ['Avanzado', 'Advanced'] },
} satisfies Record<string, Section>

export type Page = keyof typeof all

export const sections: Record<Page, Section> = all
export const pages = Object.keys(all) as Page[]
