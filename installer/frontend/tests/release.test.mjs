import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createServer } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

test('the installed window guards download and handoff', async (t) => {
  const calls = []
  let launch = async () => true
  const handlers = new Map()
  globalThis.releaseTest = {
    Events: { On: (name, callback) => handlers.set(name, callback) },
    Window: { Close: () => calls.push('close') },
    ManagerService: {
      CheckRelease: async () => { calls.push('check'); return 'v0.5.14' },
      DownloadRelease: async () => calls.push('download'),
      OpenRelease: async () => { calls.push('launch'); return launch() },
      SetUnsaved: async () => calls.push('clear'),
    },
  }
  const storage = Object.getOwnPropertyDescriptor(globalThis, 'localStorage')
  Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: { getItem: () => null } })
  const mocks = {
    '@wailsio/runtime': 'export const { Events, Window } = globalThis.releaseTest',
    '../../bindings/github.com/quiro90/unicorn/installer': 'export const { ManagerService } = globalThis.releaseTest',
    '../../bindings/events': 'export const ManagerReleaseProgress="progress", ManagerProgress="operation", ManagerLog="log", ManagerCloseRequested="close"',
  }
  const server = await createServer({
    configFile: false,
    ssr: {noExternal: ['@wailsio/runtime']},
    server: {middlewareMode: true, hmr: false, watch: null},
    plugins: [{
      name: 'release-window-fixture', enforce: 'pre',
      resolveId(id) { if (Object.hasOwn(mocks, id)) return '\0' + id },
      load(id) { return mocks[id.slice(1)] },
    }, svelte({compilerOptions: {dev: false}})],
  })
  t.after(async () => {
    await server.close()
    delete globalThis.releaseTest
    if (storage) Object.defineProperty(globalThis, 'localStorage', storage)
    else delete globalThis.localStorage
  })
  const { app } = await server.ssrLoadModule('/src/lib/app.svelte.ts')
  const button = (await server.ssrLoadModule('/src/components/ReleaseButton.svelte')).default
  const { render } = await server.ssrLoadModule('svelte/server')
  app.listen()
  await app.release.check()
  assert.deepEqual(calls, [])
  app.state = { installed: true, managerVersion: 'v0.5.13', clients: [], providers: [] }
  app.state.foreign = true
  await app.release.check()
  app.state.foreign = false
  app.state.managerVersion = 'dev'
  await app.release.check()
  assert.deepEqual(calls, [])
  app.state.managerVersion = 'v0.5.13'
  await app.release.check()
  assert.equal(app.release.tag, 'v0.5.14')
  assert.match(render(button).body, /aria-label="Nueva versión v0.5.14 disponible"/)
  await Promise.all([app.release.click(), app.release.click()])
  assert.deepEqual(calls, ['check', 'download'])
  assert.equal(app.release.phase, 'ready')
  assert.match(render(button).body, /lista para instalar/)
  app.lang = 'en'
  assert.match(render(button).body, /ready to install/)
  app.release.phase = 'download'
  handlers.get('progress')({data: {label: app.release.tag, done: 42, total: 100}})
  assert.match(render(button).body, /Downloading v0.5.14 · 42%/)
  assert.equal(app.busy, true)
  await app.close()
  await app.run('Apply', async () => calls.push('apply'))
  assert.equal(app.toast.error, true)
  assert.equal(app.op, null)
  handlers.get('progress')({data: {label: app.release.tag, done: 100, total: 100}})
  assert.match(render(button).body, /Preparing v0.5.14/)
  assert.equal(app.busy, true)
  await app.close()
  assert.deepEqual(calls, ['check', 'download'])
  app.dismiss()
  app.release.phase = 'ready'

  app.op = { running: true }
  await app.release.click()
  app.op = null
  app.pending.flush = async () => false
  await app.release.click()
  assert.equal(app.release.phase, 'ready')
  app.pending.flush = async () => true
  app.guard = {dirty: () => true}
  await app.release.click()
  assert.deepEqual(app.leaving, {close: true, release: true})
  app.leaving = null
  assert.deepEqual(calls, ['check', 'download'])
  app.guard = null
  launch = async () => { throw Error('fixture') }
  await app.release.click()
  assert.equal(app.release.phase, 'ready')
  assert.equal(app.toast.error, true)
  assert.deepEqual(calls, ['check', 'download', 'launch'])
  launch = async () => true
  await Promise.all([app.release.click(), app.release.click()])
  assert.deepEqual(calls.slice(3), ['launch', 'clear', 'close'])
  app.dismiss()
})

