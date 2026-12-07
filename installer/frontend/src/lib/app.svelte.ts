// Estado compartido de la ventana: lo que dice Go (State), lo elegido sin aplicar (draft), el
// idioma, el tema y la operación en curso con su registro.
import { Events, Window } from '@wailsio/runtime'
import { SvelteMap, SvelteSet } from 'svelte/reactivity'
import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
import type { ApplyRequest, LogEvent, ProgressEvent, State } from '../../bindings/github.com/quiro90/unicorn/installer'
import { ManagerLog, ManagerProgress } from '../../bindings/events'

export type Lang = 'es' | 'en'
export type Page = 'home' | 'agents' | 'api' | 'stats' | 'memory' | 'installed' | 'settings' | 'advanced'

// pages es el orden de la barra lateral (y de Ctrl+1…8).
export const pages: Page[] = ['home', 'agents', 'api', 'stats', 'memory', 'installed', 'settings', 'advanced']

// Choice es el modelo y la URL elegidos para un proveedor; vacíos, lo recomendado.
export interface Choice {
  model: string
  url: string
}

// Draft es lo marcado en la ventana. keys guarda solo claves nuevas, en memoria, hasta Apply;
// choices, el modelo y la URL de cada proveedor (van a apis.toml).
export interface Draft {
  clients: SvelteSet<string>
  claude: SvelteSet<string>
  codex: SvelteSet<string>
  providers: SvelteSet<string>
  keys: SvelteMap<string, string>
  choices: SvelteMap<string, Choice>
  addPath: boolean
  shortcut: boolean
}

export interface Operation {
  title: string
  // notice: se muestra como aviso en una esquina (OperationToast) y no como diálogo
  notice: boolean
  running: boolean
  error: string
  log: LogEvent[]
  progress: ProgressEvent | null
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
  toast = $state<{ text: string; error: boolean } | null>(null)
  uninstalled = $state(false)
  // setup muestra el asistente: sin instalación al abrir, hasta que la persona lo cierra
  setup = $state(false)
  #toastTimer: ReturnType<typeof setTimeout> | undefined

  t = (es: string, en: string) => (this.lang === 'en' ? en : es)

  go(page: Page, tab = '') {
    this.tab = tab
    this.page = page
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
    const old = this.draft
    this.draft = {
      clients: new SvelteSet((s.clients ?? []).filter((c) => c.selected).map((c) => c.name)),
      claude: new SvelteSet((s.claudeProfiles ?? []).filter((p) => p.selected).map((p) => p.path)),
      codex: new SvelteSet((s.codexProfiles ?? []).filter((p) => p.selected).map((p) => p.path)),
      providers: new SvelteSet((s.providers ?? []).filter((p) => p.configured).map((p) => p.name)),
      keys: new SvelteMap(),
      choices: new SvelteMap((s.providers ?? []).map((p) => [p.name, { model: p.model, url: p.url }])),
      addPath: s.installed ? s.onPath : old.addPath,
      shortcut: s.installed ? s.shortcut : old.shortcut,
    }
  }

  request(): ApplyRequest {
    const d = this.draft
    return {
      language: this.lang,
      clients: [...d.clients],
      claudeProfiles: [...d.claude],
      codexProfiles: [...d.codex],
      providers: [...d.providers].map((name) => {
        const choice = d.choices.get(name) ?? { model: '', url: '' }
        return { name, key: d.keys.get(name) ?? '', model: choice.model, url: choice.url }
      }),
      addPath: d.addPath,
      shortcut: d.shortcut,
    }
  }

  // run ejecuta una operación del servicio mostrando su registro; devuelve si terminó bien.
  // notice la muestra como aviso discreto: la ventana se sigue usando mientras corre.
  async run(title: string, call: () => Promise<unknown>, notice = false): Promise<boolean> {
    if (this.op?.running) {
      this.say(this.t('Hay una operación en curso: esperá a que termine.', 'An operation is running: wait for it to finish.'), true)
      return false
    }
    this.op = { title, notice, running: true, error: '', log: [], progress: null }
    try {
      await call()
      this.op.running = false
      this.draft.keys.clear() // ya están en el almacén: no se quedan en memoria
      return true
    } catch (err) {
      this.op.running = false
      this.op.error = errorText(err)
      return false
    }
  }

  setLang(lang: Lang) {
    this.lang = lang
    ManagerService.SetLanguage(lang).catch((err) => this.say(errorText(err), true))
  }

  toggleTheme() {
    this.dark = !this.dark
    localStorage.setItem('theme', this.dark ? 'dark' : 'light')
  }

  say(text: string, error = false) {
    this.toast = { text, error }
    clearTimeout(this.#toastTimer)
    this.#toastTimer = setTimeout(() => (this.toast = null), 3500)
  }

  listen() {
    Events.On(ManagerLog, (ev) => this.op?.log.push(ev.data))
    Events.On(ManagerProgress, (ev) => {
      if (this.op) this.op.progress = ev.data
    })
  }

  minimise = () => Window.Minimise()
  toggleMaximise = () => Window.ToggleMaximise()
  // con una operación en curso no se cierra: dejaría una descarga o una calibración a medias
  // (Go también cancela el cierre desde el sistema)
  close = () => {
    if (this.op?.running) {
      this.say(this.t('Esperá a que termine la operación en curso.', 'Wait for the running operation to finish.'), true)
      return
    }
    Window.Close()
  }
}

function emptyDraft(): Draft {
  return { clients: new SvelteSet(), claude: new SvelteSet(), codex: new SvelteSet(), providers: new SvelteSet(), keys: new SvelteMap(), choices: new SvelteMap(), addPath: true, shortcut: false }
}

export function errorText(err: unknown): string {
  if (err instanceof Error) return err.message
  if (typeof err === 'object' && err && 'message' in err) return String((err as { message: unknown }).message)
  return String(err)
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
