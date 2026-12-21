import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createServer } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { modules } from './modules.mjs'

const [{ Carousel }] = await modules('/src/lib/carousel.svelte.ts')

function fakeTimer() {
  let nextId = 1
  const pending = new Map()
  return {
    timer: {
      set: (fn, ms) => {
        const id = nextId++
        pending.set(id, { fn, ms })
        return id
      },
      clear: (id) => { pending.delete(id) },
    },
    size: () => pending.size,
    delays: () => [...pending.values()].map((item) => item.ms),
    fire: () => {
      const first = pending.entries().next()
      assert.equal(first.done, false, 'expected a scheduled timer')
      const [id, item] = first.value
      pending.delete(id)
      item.fn()
    },
  }
}

test('carousel rotates every 5s, pauses on hover/focus and resets on manual selection', () => {
  const clock = fakeTimer()
  const c = new Carousel(2, 5000, clock.timer)
  c.start(false)
  assert.equal(c.index, 0)
  assert.deepEqual(clock.delays(), [5000])

  clock.fire()
  assert.equal(c.index, 1)
  assert.deepEqual(clock.delays(), [5000])

  clock.fire()
  assert.equal(c.index, 0)

  // pausa al pasar el mouse y mantiene pausa si también recibe foco
  c.setHover(true)
  assert.equal(c.paused, true)
  assert.equal(clock.size(), 0)

  c.setFocus(true)
  c.setHover(false)
  assert.equal(c.paused, true)
  assert.equal(clock.size(), 0)

  c.setFocus(false)
  assert.equal(c.paused, false)
  assert.deepEqual(clock.delays(), [5000])

  // selección manual cambia de cartel y reinicia el temporizador
  c.select(1)
  assert.equal(c.index, 1)
  assert.equal(clock.size(), 1)
  c.select(-1)
  c.select(5)
  assert.equal(c.index, 1)

  c.stop()
  assert.equal(clock.size(), 0)
})

test('carousel respects reduced motion while allowing manual dot selection', () => {
  const clock = fakeTimer()
  const c = new Carousel(2, 5000, clock.timer)
  c.start(true)
  assert.equal(clock.size(), 0)

  c.select(1)
  assert.equal(c.index, 1)
  assert.equal(clock.size(), 0)

  c.setReducedMotion(false)
  assert.deepEqual(clock.delays(), [5000])
  clock.fire()
  assert.equal(c.index, 0)
  c.stop()
})

test('openHub opens Unicorn Hub URL, reports errors, and TitleBar/Home render in ES and EN', async (t) => {
  const opened = []
  let failOpen = false
  globalThis.hubTest = {
    Browser: {
      OpenURL: async (url) => {
        opened.push(url)
        if (failOpen) throw Error('browser unavailable')
      },
    },
    Events: { On: () => {} },
    Window: { Minimise: () => {}, ToggleMaximise: () => {}, Close: () => {} },
    ManagerService: {
      Stats: async () => ({ available: false }),
      Diagnostics: async () => ({ version: 'v0.5.14', models: [] }),
    },
  }
  const storage = Object.getOwnPropertyDescriptor(globalThis, 'localStorage')
  Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: { getItem: () => null } })
  const mocks = {
    '@wailsio/runtime': 'export const { Browser, Events, Window } = globalThis.hubTest',
    '../../bindings/github.com/quiro90/unicorn/installer': 'export const { ManagerService } = globalThis.hubTest',
    '../../bindings/events': 'export const ManagerReleaseProgress="p", ManagerProgress="o", ManagerLog="l", ManagerCloseRequested="c"',
  }
  const server = await createServer({
    configFile: false,
    ssr: { noExternal: ['@wailsio/runtime'] },
    server: { middlewareMode: true, hmr: false, watch: null },
    plugins: [{
      name: 'hub-fixture', enforce: 'pre',
      resolveId(id) { if (Object.hasOwn(mocks, id)) return '\0' + id },
      load(id) { return mocks[id.slice(1)] },
    }, svelte({ compilerOptions: { dev: false } })],
  })
  t.after(async () => {
    await server.close()
    delete globalThis.hubTest
    if (storage) Object.defineProperty(globalThis, 'localStorage', storage)
    else delete globalThis.localStorage
  })

  const { app, HUB_URL } = await server.ssrLoadModule('/src/lib/app.svelte.ts')
  const TitleBar = (await server.ssrLoadModule('/src/components/TitleBar.svelte')).default
  const Home = (await server.ssrLoadModule('/src/views/Home.svelte')).default
  const { render } = await server.ssrLoadModule('svelte/server')

  assert.equal(HUB_URL, 'https://hub.unicornhub.cloud/')
  await app.openHub()
  assert.deepEqual(opened, ['https://hub.unicornhub.cloud/'])
  assert.equal(app.toast, null)

  failOpen = true
  await app.openHub()
  assert.equal(app.toast?.error, true)
  assert.match(app.toast?.text ?? '', /Unicorn Hub/)
  app.dismiss()

  const barEs = render(TitleBar, { props: { label: 'Resumen' } }).body
  assert.match(barEs, /Unicorn Hub/)
  assert.match(barEs, /Abrir Unicorn Hub en el navegador/)

  const homeEs = render(Home).body
  assert.match(homeEs, /Tu espacio de trabajo/)
  assert.match(homeEs, /Gestioná memoria y conexión web/)
  assert.match(homeEs, /Conectar MCP/)
  assert.match(homeEs, /unicorn\.pet\.runner\.png/)
  assert.equal((homeEs.match(/class="hero-dot\b/g) ?? []).length, 2)

  app.lang = 'en'
  const barEn = render(TitleBar, { props: { label: 'Overview' } }).body
  assert.match(barEn, /Open Unicorn Hub in your browser/)

  const homeEn = render(Home).body
  assert.match(homeEn, /Your workspace/)
  assert.match(homeEn, /Manage memory and web access/)
  assert.match(homeEn, /Connect MCP/)
})
