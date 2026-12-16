// Lo marcado en Agentes, Servicios API y el asistente: cómo sale del estado, en qué difiere de lo
// aplicado y qué se le pide a Go. El borrador vivo es uno solo y lo tiene la app (app.draft).
import { SvelteMap, SvelteSet } from 'svelte/reactivity'
import type { ApplyRequest, ProfileState, Shortcuts, State } from '../../bindings/github.com/quiro90/unicorn/installer'

// Choice es el modelo y la URL elegidos para un proveedor; vacíos, lo recomendado.
export interface Choice {
  model: string
  url: string
}

// Draft es lo marcado en la ventana. profiles tiene los perfiles marcados por nombre de cliente
// (solo los clientes que State informa con perfiles); keys guarda solo claves nuevas, en
// memoria, hasta Apply; choices, el modelo y la URL de cada proveedor (van a apis.toml);
// shortcuts, los accesos directos elegidos en el asistente (Apply no los usa).
export interface Draft {
  clients: SvelteSet<string>
  profiles: SvelteMap<string, SvelteSet<string>>
  providers: SvelteSet<string>
  priority: string[]
  reuse: SvelteMap<string, string>
  keys: SvelteMap<string, string>
  choices: SvelteMap<string, Choice>
  shortcuts: Shortcuts
}

export function emptyDraft(): Draft {
  return { clients: new SvelteSet(), profiles: new SvelteMap(), priority: [], providers: new SvelteSet(), reuse: new SvelteMap(), keys: new SvelteMap(), choices: new SvelteMap(), shortcuts: { menu: true, desktop: true } }
}

// draftFrom es lo aplicado (o lo propuesto, sin instalación), sin claves nuevas ni reusos.
export function draftFrom(s: State): Draft {
  return {
    clients: new SvelteSet(selectedClients(s)),
    profiles: new SvelteMap((s.clients ?? []).filter((c) => c.profiles).map((c) => [c.name, new SvelteSet(selectedPaths(c.profiles))])),
    priority: (s.providers ?? []).map((p) => p.name),
    providers: new SvelteSet(configured(s)),
    reuse: new SvelteMap(),
    keys: new SvelteMap(),
    choices: new SvelteMap((s.providers ?? []).map((p) => [p.name, { model: p.model, url: p.url }])),
    shortcuts: { ...s.shortcuts },
  }
}

export function agentsDiffer(s: State, d: Draft): boolean {
  return differs(d.clients, selectedClients(s))
    || (s.clients ?? []).some((c) => c.profiles && differs(d.profiles.get(c.name) ?? new Set(), selectedPaths(c.profiles)))
}

export function apiDiffers(s: State, d: Draft): boolean {
  const active = activeProviders(d)
  const applied = configured(s)
  if (active.length !== applied.length || active.some((name, i) => name !== applied[i])) return true
  if ([...d.keys.values()].some((k) => k.trim() !== '')) return true
  return (s.providers ?? []).some((p) => {
    const c = d.choices.get(p.name)
    return c != null && (c.model !== p.model || c.url !== p.url)
  })
}

export function requestFrom(s: State | null, d: Draft, language: string): ApplyRequest {
  return {
    language,
    clients: [...d.clients],
    profiles: Object.fromEntries([...d.profiles].map(([name, chosen]) => [name, [...chosen]])),
    providers: activeProviders(d).map((name) => {
      const choice = d.choices.get(name) ?? { model: '', url: '' }
      return { name, reuseFrom: d.reuse.get(name) ?? '', key: d.keys.get(name) ?? '', model: choice.model, url: choice.url }
    }),
    // solo lo que la persona desmarcó de lo configurado: un proveedor que falta no se borra
    remove: configured(s).filter((name) => !d.providers.has(name)),
    shortcuts: { ...d.shortcuts },
  }
}

// chosenProfiles son los perfiles marcados de los agentes marcados.
export function chosenProfiles(d: Draft): string[] {
  return [...d.profiles].filter(([name]) => d.clients.has(name)).flatMap(([, chosen]) => [...chosen])
}

const selectedClients = (s: State) => (s.clients ?? []).filter((c) => c.selected).map((c) => c.name)
const selectedPaths = (profiles: ProfileState[] | null | undefined) => (profiles ?? []).filter((p) => p.selected).map((p) => p.path)
const configured = (s: State | null) => (s?.providers ?? []).filter((p) => p.configured).map((p) => p.name)
const activeProviders = (d: Draft) => d.priority.filter((name) => d.providers.has(name))

// differs dice si lo marcado no es exactamente lo aplicado.
function differs(marked: Set<string>, applied: string[]): boolean {
  return marked.size !== applied.length || applied.some((x) => !marked.has(x))
}
