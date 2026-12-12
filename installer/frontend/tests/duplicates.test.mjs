import assert from 'node:assert/strict'
import { after, before, beforeEach, test } from 'node:test'
import { createServer } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

const group = (fingerprint, kind, topic = 'Base') => ({
  fingerprint, kind, project: 'C:/p', topic,
  lines: [
    { id: 1, text: `Línea ${fingerprint}`, origins: [{ at: '', agent: 'claude', session: 's1' }] },
    { id: 2, text: `línea ${fingerprint}`, origins: [{ at: '2026-12-09', agent: 'codex', session: 's2' }] },
  ],
})
const found = (...groups) => ({ notes: 5, redundant: groups.length, groups })

let server, Duplicates, Detail, render
before(async () => {
  const storage = { getItem: () => null }
  Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: storage })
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
      name: 'duplicates-fixture', enforce: 'pre',
      resolveId(id) { if (Object.hasOwn(mocks, id)) return '\0' + id },
      load(id) { return mocks[id.slice(1)] },
    }, svelte({ compilerOptions: { dev: false } })],
  })
  Duplicates = (await server.ssrLoadModule('/src/lib/duplicates.svelte.ts')).Duplicates
  Detail = (await server.ssrLoadModule('/src/components/SessionsDuplicates.svelte')).default
  render = (await server.ssrLoadModule('svelte/server')).render
})
after(() => server.close())

// el servicio falso: cada llamada espera a que la prueba la resuelva
let calls, errors, proposal
const reply = (value) => calls.at(-1).resolve(value)
beforeEach(() => {
  calls = []
  errors = []
  const call = (name) => (args) => new Promise((resolve, reject) => calls.push({ name, args, resolve, reject }))
  proposal = new Duplicates({ analyze: call('analyze'), combine: call('combine'), fail: (err) => errors.push(err.message) })
})
async function analyzed(...groups) {
  const done = proposal.analyze()
  reply(found(...groups))
  await done
}

test('an analysis blocks another and preselects only the verified groups', async () => {
  const done = proposal.analyze()
  assert.equal(proposal.working, 'analyzing')
  await proposal.analyze()
  assert.equal(calls.length, 1)
  reply(found(group('a', 'verified'), group('b', 'possible'), group('c', 'verified', 'Alfa')))
  await done
  assert.equal(proposal.working, null)
  assert.deepEqual(proposal.chosen, ['a', 'c'])
  assert.deepEqual([proposal.count('verified'), proposal.count('possible')], [2, 1])
  assert.deepEqual(proposal.topics('verified').map((t) => t.topic), ['Alfa', 'Base'])
})

test('without a choice nothing is sent, and a double click sends the choice once', async () => {
  await analyzed(group('b', 'possible'))
  assert.equal(await proposal.apply(), null)
  assert.equal(calls.length, 1)
  proposal.toggle('b')
  const [first, second] = [proposal.apply(), proposal.apply()]
  assert.deepEqual(calls.slice(1).map((c) => [c.name, c.args]), [['combine', ['b']]])
  reply(1)
  assert.deepEqual([await first, await second], [1, null])
  assert.equal(proposal.analysis, null)
})

test('a failure keeps the proposal and gives the controls back', async () => {
  await analyzed(group('a', 'verified'))
  const done = proposal.apply()
  calls.at(-1).reject(new Error('analyze again'))
  assert.equal(await done, null)
  assert.deepEqual(errors, ['analyze again'])
  assert.ok(proposal.applicable)
  const retry = proposal.analyze()
  calls.at(-1).reject(new Error('locked'))
  await retry
  assert.deepEqual([errors.at(-1), proposal.working, proposal.analysis], ['locked', null, null])
})

test('a run expires the proposal and a late answer does not bring it back', async () => {
  await analyzed(group('a', 'verified'))
  proposal.expire()
  assert.ok(proposal.expired && !proposal.applicable)
  assert.equal(await proposal.apply(), null)
  const late = proposal.analyze()
  proposal.expire()
  assert.equal(proposal.working, null)
  reply(found(group('z', 'verified')))
  await late
  assert.equal(proposal.analysis, null)
})

test('the details show both kinds with every copy, and opening them applies nothing', async () => {
  await analyzed(group('a', 'verified'), group('b', 'possible'))
  const props = { duplicates: proposal, disabled: false, onapply() {}, onclose() {} }
  const { body } = render(Detail, { props })
  for (const text of ['Comprobados', 'Posibles', 'Sin fecha', '2026-12-09', 'línea b', '(1)']) assert.ok(body.includes(text), text)
  assert.equal(body.match(/type="checkbox" checked/g)?.length, 1)
  assert.equal(calls.length, 1)
})
