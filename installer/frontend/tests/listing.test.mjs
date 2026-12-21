import assert from 'node:assert/strict'
import { after, before, beforeEach, mock, test } from 'node:test'
import { createServer } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

let server, ProjectListing, app
before(async () => {
  Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: { getItem: () => null } })
  const mocks = {
    '@wailsio/runtime': 'export const Events = { On() {} }, Window = {}',
    '../../bindings/github.com/quiro90/unicorn/installer': 'export const ManagerService = {}',
    '../../bindings/events': 'export const ManagerReleaseProgress="a", ManagerProgress="b", ManagerLog="c", ManagerCloseRequested="d"',
  }
  server = await createServer({
    configFile: false,
    ssr: { noExternal: ['@wailsio/runtime'] },
    server: { middlewareMode: true, hmr: false, watch: null },
    plugins: [{
      name: 'listing-fixture', enforce: 'pre',
      resolveId(id) { if (Object.hasOwn(mocks, id)) return '\0' + id },
      load(id) { return mocks[id.slice(1)] },
    }, svelte({ compilerOptions: { dev: false } })],
  })
  ProjectListing = (await server.ssrLoadModule('/src/lib/listing.svelte.ts')).ProjectListing
  app = (await server.ssrLoadModule('/src/lib/app.svelte.ts')).app
})
after(() => server.close())

// cada pedido espera a que la prueba lo resuelva
let calls, listing
beforeEach(() => {
  calls = []
  app.dismiss()
  listing = new ProjectListing((...args) => new Promise((resolve, reject) => calls.push({ args, resolve, reject })))
})

test('a late answer never shows under another project', async () => {
  const first = listing.open('A'), second = listing.open('B')
  calls[1].resolve({ total: 1, from: 'B' })
  await second
  calls[0].resolve({ total: 1, from: 'A' })
  await first
  assert.deepEqual([listing.project, listing.data.from], ['B', 'B'])
})

test('opening another project does not leave the previous rows while it loads', async () => {
  const first = listing.open('A')
  calls[0].resolve({ total: 1, from: 'A' })
  await first
  void listing.open('B')
  assert.deepEqual([listing.project, listing.data], ['B', null])
})

test('closing forgets the delayed search, the pending answer and its error', async (t) => {
  mock.timers.enable({ apis: ['setTimeout'] })
  t.after(() => mock.timers.reset())
  const opened = listing.open('A')
  listing.search('x')
  listing.close()
  mock.timers.tick(1000)
  assert.equal(calls.length, 1)
  calls[0].reject(new Error('tarde'))
  await opened
  assert.deepEqual([listing.data, app.toast], [null, null])
})

test('the current answer still shows, and its error is told', async () => {
  const opened = listing.open('A')
  assert.deepEqual(calls[0].args, ['A', '', 0, 25])
  calls[0].resolve({ total: 60, from: 'A' })
  await opened
  assert.equal(listing.data.from, 'A')
  listing.page(1)
  assert.equal(calls[1].args[2], 25)
  const again = listing.load()
  calls[2].reject(new Error('ocupada'))
  await again
  assert.equal(app.toast.text, 'ocupada')
  assert.equal(listing.data.from, 'A')
})
