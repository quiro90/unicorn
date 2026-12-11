// Estado compartido de la ventana: lo que dice Go (State), lo elegido sin aplicar (draft), el
// idioma, el tema y la operación en curso con su registro.
import { Events, Window } from '@wailsio/runtime'
import { SvelteMap, SvelteSet } from 'svelte/reactivity'
import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
import type { ApplyRequest, LogEvent, NextStep, ProfileState, ProgressEvent, Shortcuts, State } from '../../bindings/github.com/quiro90/unicorn/installer'
import { ManagerCloseRequested, ManagerLog, ManagerProgress, ManagerReleaseProgress } from '../../bindings/events'
import { errorText } from './errors'
import { Pending } from './pending.svelte'
import { Release } from './release.svelte'

export type Lang = 'es' | 'en'
export type Page = 'home' | 'agents' | 'api' | 'stats' | 'memory' | 'installed' | 'settings' | 'advanced'

// pages es el orden de la barra lateral (y de Ctrl+1…8).
export const pages: Page[] = ['home', 'agents', 'api', 'stats', 'memory', 'installed', 'settings', 'advanced']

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

// Guard es el borrador propio de una vista (Avanzado): se pierde al salir, así que la app pregunta.
export interface Guard {
  dirty: () => boolean
  save: () => Promise<boolean>
  discard: () => void
}

// ToastAction es el botón de un aviso (Deshacer).
export type ToastAction = { label: string; run: () => void }

// Leaving es una salida en espera de respuesta: cerrar la app o ir a otra página.
export type Leaving = { close: true; release?: boolean } | { close: false; page: Page; tab: string }

export interface Operation {
  title: string
  // place: la página que la muestra en su tarjeta (OperationInline); vacía, la muestra la vista
  // que la lanzó (el asistente)
  place: Page | ''
  running: boolean
  error: string
  log: LogEvent[]
  progress: ProgressEvent | null
  // next: lo que la persona tiene que hacer en cada agente al terminar (NextSteps.svelte)
  next: NextStep[]
}

class AppState {
  state = $state<State | null>(null)
  lang = $state<Lang>('es')
  dark = $state(localStorage.getItem('theme') === 'dark')
  page = $state<Page>('home')
  // tab es la pestaña con la que abre la próxima página (Memorias › Sesiones, Instalados ›
  // Programas); la página la lee al abrir y la limpia
  tab = $state('')
  draft = $state<Draft>(emptyDraft())
  op = $state<Operation | null>(null)
  toast = $state<{ text: string; error: boolean; action?: ToastAction } | null>(null)
  // el cambio que se guarda en unos segundos, con Deshacer (lib/pending.svelte.ts)
  pending = new Pending(this)
  uninstalled = $state(false)
  // setup muestra el asistente: sin instalación al abrir, hasta que la persona lo cierra
  setup = $state(false)
  // opening y openError: la apertura del Manager instalado al terminar (openInstalled)
  opening = $state(false)
  openError = $state('')
  // la versión nueva de la barra de título (lib/release.svelte.ts)
  release = new Release(this)
  // busy: Go está ocupado con una operación o con la versión nueva; lo no permitido se deshabilita
  busy = $derived(!!this.op?.running || this.release.busy)
  guard = $state<Guard | null>(null)
  leaving = $state<Leaving | null>(null)
  // agentsDirty y apiDirty: lo marcado en cada sección difiere de lo aplicado. Comparten un
  // solo Aplicar cambios, que guarda las dos; cada página avisa si la otra también cambió.
  agentsDirty = $derived.by(() => this.#agentsDiffer())
  apiDirty = $derived.by(() => this.#apiDiffers())
  draftDirty = $derived(this.agentsDirty || this.apiDirty)
  // unsaved: hay algo que se perdería al cerrar (Go lo sabe para Alt+F4 y la barra de tareas)
  unsaved = $derived(this.draftDirty || (this.guard?.dirty() ?? false) || this.pending.active)
  #toastTimer: ReturnType<typeof setTimeout> | undefined

  t = (es: string, en: string) => (this.lang === 'en' ? en : es)

  go(page: Page, tab = '') {
    this.tab = tab
    this.page = page
  }

  // requestPage cambia de página, salvo que la actual tenga un borrador propio sin guardar.
  requestPage(page: Page, tab = '') {
    if (page !== this.page && this.guard?.dirty()) this.leaving = { close: false, page, tab }
    else this.go(page, tab)
  }

  #agentsDiffer(): boolean {
    const s = this.state, d = this.draft
    if (!s?.installed || this.setup) return false
    return differs(d.clients, (s.clients ?? []).filter((c) => c.selected).map((c) => c.name))
      || (s.clients ?? []).some((c) => c.profiles && differs(d.profiles.get(c.name) ?? new Set(), selectedPaths(c.profiles)))
  }

  #apiDiffers(): boolean {
    const s = this.state, d = this.draft
    if (!s?.installed || this.setup) return false
    const active = d.priority.filter((name) => d.providers.has(name))
    const configured = this.#configured()
    if (active.length !== configured.length || active.some((name, i) => name !== configured[i])) return true
    if ([...d.keys.values()].some((k) => k.trim() !== '')) return true
    return (s.providers ?? []).some((p) => {
      const c = d.choices.get(p.name)
      return c != null && (c.model !== p.model || c.url !== p.url)
    })
  }

  #configured(): string[] {
    return (this.state?.providers ?? []).filter((p) => p.configured).map((p) => p.name)
  }

  // takeTab devuelve la pestaña pedida si es una de las de la página, y la limpia.
  takeTab<T extends string>(allowed: readonly T[], fallback: T): T {
    const tab = this.tab as T
    this.tab = ''
    return allowed.includes(tab) ? tab : fallback
  }

  // load relee el estado; keepDraft conserva lo marcado sin aplicar (cambios rápidos).
  async load(keepDraft = false) {
    const state = await ManagerService.State()
    if (!this.state) this.lang = state.language === 'en' ? 'en' : 'es'
    this.state = state
    if (!keepDraft) this.resetDraft()
  }

  // resetDraft vuelve lo marcado a lo que está aplicado (o a lo propuesto, sin instalación).
  resetDraft() {
    const s = this.state
    if (!s) return
    this.draft = {
      clients: new SvelteSet((s.clients ?? []).filter((c) => c.selected).map((c) => c.name)),
      profiles: new SvelteMap((s.clients ?? []).filter((c) => c.profiles).map((c) => [c.name, new SvelteSet(selectedPaths(c.profiles))])),
      priority: (s.providers ?? []).map((p) => p.name),
      providers: new SvelteSet((s.providers ?? []).filter((p) => p.configured).map((p) => p.name)),
      reuse: new SvelteMap(),
      keys: new SvelteMap(),
      choices: new SvelteMap((s.providers ?? []).map((p) => [p.name, { model: p.model, url: p.url }])),
      shortcuts: { ...s.shortcuts },
    }
  }

  request(): ApplyRequest {
    const d = this.draft
    return {
      language: this.lang,
      clients: [...d.clients],
      profiles: Object.fromEntries([...d.profiles].map(([name, chosen]) => [name, [...chosen]])),
      providers: d.priority.filter((name) => d.providers.has(name)).map((name) => {
        const choice = d.choices.get(name) ?? { model: '', url: '' }
        return { name, reuseFrom: d.reuse.get(name) ?? '', key: d.keys.get(name) ?? '', model: choice.model, url: choice.url }
      }),
      // solo lo que la persona desmarcó de lo configurado: un proveedor que falta no se borra
      remove: this.#configured().filter((name) => !d.providers.has(name)),
      shortcuts: { ...d.shortcuts },
    }
  }

  // run ejecuta una operación del servicio mostrando su registro; devuelve si terminó bien.
  // place la muestra en la tarjeta de esa página: la ventana se sigue usando mientras corre y
  // lo que no se puede hacer a la vez se deshabilita con busy.
  async run(title: string, call: () => Promise<unknown>, place: Page | '' = ''): Promise<boolean> {
    if (this.#refuseWhileBusy()) return false
    this.op = { title, place, running: true, error: '', log: [], progress: null, next: [] }
    try {
      await call()
      this.op.running = false
      return true
    } catch (err) {
      this.op.running = false
      this.op.error = errorText(err)
      return false
    }
  }

  async openInstalled() {
    if (this.opening) return
    this.opening = true
    this.openError = ''
    try {
      if (await ManagerService.OpenInstalled()) {
        await this.closeNow()
        return
      }
      await this.load()
      this.op = null
      this.page = 'home'
      this.setup = false
    } catch (err) {
      this.openError = errorText(err)
    }
    this.opening = false
  }

  setLang(lang: Lang) {
    this.lang = lang
    ManagerService.SetLanguage(lang).catch((err) => this.say(errorText(err), true))
  }

  toggleTheme() {
    this.dark = !this.dark
    localStorage.setItem('theme', this.dark ? 'dark' : 'light')
  }

  say(text: string, error = false, action?: ToastAction, ms = 3500) {
    this.toast = { text, error, action }
    clearTimeout(this.#toastTimer)
    this.#toastTimer = setTimeout(() => (this.toast = null), ms)
  }

  dismiss() {
    clearTimeout(this.#toastTimer)
    this.toast = null
  }

  // los controles ya se ven deshabilitados con busy; esto cubre Alt+F4 y los atajos que llegan
  // igual, con un solo aviso para cualquier operación
  #refuseWhileBusy(): boolean {
    if (!this.busy) return false
    this.say(this.t('Hay una operación en curso: esperá a que termine.', 'An operation is running: wait for it to finish.'), true)
    return true
  }

  listen() {
    Events.On(ManagerReleaseProgress, ({ data }) => this.release.progress(data))
    Events.On(ManagerLog, (ev) => {
      if (this.op) {
        this.op.log.push(ev.data)
        this.op.progress = null
      }
    })
    Events.On(ManagerProgress, (ev) => {
      if (this.op) this.op.progress = ev.data
    })
    // Alt+F4 o la barra de tareas con cambios sin aplicar: Go frenó el cierre y pide preguntar
    Events.On(ManagerCloseRequested, () => this.close())
  }

  minimise = () => Window.Minimise()
  toggleMaximise = () => Window.ToggleMaximise()
  // con una operación en curso no se cierra: dejaría una descarga o una calibración a medias
  // (Go también cancela el cierre desde el sistema); un cambio con Deshacer pendiente se guarda
  // ya, sin preguntar (si no se pudo guardar, no se cierra: el aviso de error queda a la vista);
  // con cambios sin aplicar, se pregunta
  close = async () => {
    if (this.#refuseWhileBusy()) return
    if (!(await this.pending.flush())) return
    if (this.unsaved) this.leaving = { close: true }
    else this.closeNow()
  }

  // closeNow cierra sin preguntar: primero le avisa a Go que ya no hay nada que perder
  closeNow = async () => {
    this.leaving = null
    await ManagerService.SetUnsaved(false)
    await Window.Close()
  }

}

// chosenProfiles son los perfiles marcados de los agentes marcados.
export function chosenProfiles(d: Draft): string[] {
  return [...d.profiles].filter(([name]) => d.clients.has(name)).flatMap(([, chosen]) => [...chosen])
}

function selectedPaths(profiles: ProfileState[] | null | undefined): string[] {
  return (profiles ?? []).filter((p) => p.selected).map((p) => p.path)
}

// percent es el avance de la operación en %, 0 si no informa un total.
export function percent(op: Operation | null): number {
  const p = op?.progress
  return p && p.total > 0 ? Math.min(100, Math.round((p.done * 100) / p.total)) : 0
}

// differs dice si lo marcado no es exactamente lo aplicado.
function differs(marked: Set<string>, applied: string[]): boolean {
  return marked.size !== applied.length || applied.some((x) => !marked.has(x))
}

function emptyDraft(): Draft {
  return { clients: new SvelteSet(), profiles: new SvelteMap(), priority: [], providers: new SvelteSet(), reuse: new SvelteMap(), keys: new SvelteMap(), choices: new SvelteMap(), shortcuts: { menu: true, desktop: true } }
}

export const app = new AppState()

// monogram son las dos letras de la ficha de un agente o proveedor ("Claude Code" → CC, "Codex" → CO).
export function monogram(name: string): string {
  const words = name.replace(/\(.*\)/, '').trim().split(/\s+/)
  return (words.length > 1 ? words[0][0] + words[1][0] : words[0].slice(0, 2)).toUpperCase()
}

// Formatos de números y tamaños en el idioma elegido.
export const fmt = {
  num: (n: number) => n.toLocaleString(app.lang === 'en' ? 'en-US' : 'es-AR'),
  mb: (bytes: number) => `${Math.round(bytes / 1048576).toLocaleString(app.lang === 'en' ? 'en-US' : 'es-AR')} MB`,
  date: (secs: number) => (secs ? new Date(secs * 1000).toLocaleDateString(app.lang === 'en' ? 'en-US' : 'es-AR') : '—'),
  ms: (ms: number) => (ms >= 1000 ? `${(ms / 1000).toFixed(1)} s` : `${ms} ms`),
}
