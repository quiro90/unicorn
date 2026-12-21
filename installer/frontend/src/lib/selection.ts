// Lo marcado en Agentes y el asistente: cómo sale del estado, en qué difiere de lo aplicado y qué
// se le pide a Go. El borrador vivo es uno solo y lo tiene la app (app.draft).
import { SvelteMap, SvelteSet } from 'svelte/reactivity'
import type { ApplyRequest, ProfileState, Shortcuts, State } from '../../bindings/github.com/quiro90/unicorn/installer'

// Draft es lo marcado en la ventana. profiles tiene los perfiles marcados por nombre de cliente
// (solo los clientes que State informa con perfiles); shortcuts, los accesos directos elegidos en
// el asistente (Apply no los usa).
export interface Draft {
  clients: SvelteSet<string>
  profiles: SvelteMap<string, SvelteSet<string>>
  shortcuts: Shortcuts
}

export function emptyDraft(): Draft {
  return { clients: new SvelteSet(), profiles: new SvelteMap(), shortcuts: { menu: true, desktop: true } }
}

// draftFrom es lo aplicado (o lo propuesto, sin instalación).
export function draftFrom(s: State): Draft {
  return {
    clients: new SvelteSet(selectedClients(s)),
    profiles: new SvelteMap((s.clients ?? []).filter((c) => c.profiles).map((c) => [c.name, new SvelteSet(selectedPaths(c.profiles))])),
    shortcuts: { ...s.shortcuts },
  }
}

export function agentsDiffer(s: State, d: Draft): boolean {
  return differs(d.clients, selectedClients(s))
    || (s.clients ?? []).some((c) => c.profiles && differs(d.profiles.get(c.name) ?? new Set(), selectedPaths(c.profiles)))
}

export function requestFrom(d: Draft, language: string): ApplyRequest {
  return {
    language,
    clients: [...d.clients],
    profiles: Object.fromEntries([...d.profiles].map(([name, chosen]) => [name, [...chosen]])),
    shortcuts: { ...d.shortcuts },
  }
}

// chosenProfiles son los perfiles marcados de los agentes marcados.
export function chosenProfiles(d: Draft): string[] {
  return [...d.profiles].filter(([name]) => d.clients.has(name)).flatMap(([, chosen]) => [...chosen])
}

const selectedClients = (s: State) => (s.clients ?? []).filter((c) => c.selected).map((c) => c.name)
const selectedPaths = (profiles: ProfileState[] | null | undefined) => (profiles ?? []).filter((p) => p.selected).map((p) => p.path)

// differs dice si lo marcado no es exactamente lo aplicado.
function differs(marked: Set<string>, applied: string[]): boolean {
  return marked.size !== applied.length || applied.some((x) => !marked.has(x))
}
