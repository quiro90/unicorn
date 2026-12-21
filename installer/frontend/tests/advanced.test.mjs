import assert from 'node:assert/strict'
import { beforeEach, test } from 'node:test'
import { modules } from './modules.mjs'

const [{ AdvancedDraft }, values, { texts, groups, units }] = await modules(
  '/src/lib/advanced/draft.svelte.ts', '/src/lib/advanced/values.ts', '/src/lib/advanced/labels.ts')
const es = (text) => text
const en = (_, text) => text
const setting = (key, o = {}) => ({ key, tab: 'search', group: 'output', unit: 'results', kind: 'int', min: 1, max: 50, step: 1, default: 10, value: 10, ...o })

// ---- valores

test('patterns are trimmed, in order and without empty lines', () => {
  assert.deepEqual(values.globs('  dist/ \n\n*.min.js\n'), ['dist/', '*.min.js'])
  assert.deepEqual(values.globs(' \n'), [])
})

test('what is out of range is marked', () => {
  const int = setting('x'), weight = setting('w', { kind: 'float', min: 0, max: 1 }), list = setting('g', { kind: 'globs', max: 2 })
  for (const [s, v, bad] of [[int, 1, false], [int, 50, false], [int, 0, true], [int, 51, true], [int, 1.5, true], [int, NaN, true],
    [weight, 0.35, false], [weight, 1.01, true], [list, ['a', 'b'], false], [list, ['a', 'b', 'c'], true]]) {
    assert.equal(values.outside(s, v), bad, `${s.key} ${v}`)
  }
})

test('the hint has the key, the range and the default in the chosen language', () => {
  assert.equal(values.tip(setting('a.b'), es), 'a.b · rango 1–50 · por defecto 10 resultados')
  assert.equal(values.tip(setting('a.b', { unit: 'mb', min: 64, max: 2048, default: 512 }), en), 'a.b · range 64–2048 · default 512 MB')
  assert.equal(values.tip(setting('a.b', { kind: 'globs', max: 9, default: [], unit: '' }), es), 'a.b · rango hasta 9 · por defecto —')
  assert.equal(values.tip(setting('a.b', { unit: 'nueva' }), en), 'a.b · range 1–50 · default 10')
})

test('only neighbours of a group go together, in the received order', () => {
  const list = [setting('1'), setting('2'), setting('3', { group: 'run' }), setting('4')]
  assert.deepEqual(values.groupsOf(list).map(([g, s]) => [g, s.map((x) => x.key)]), [['output', ['1', '2']], ['run', ['3']], ['output', ['4']]])
})

test('every text has both languages', () => {
  for (const [key, text] of Object.entries(texts)) assert.ok(text.length === 4 && text.every(Boolean), key)
  for (const [key, text] of Object.entries(groups)) assert.ok(text.length === 3 && text.every(Boolean), key)
  for (const [key, text] of Object.entries(units)) assert.equal(text.length, 2, key)
})

// ---- borrador

let calls, fail, said, edit, saved
beforeEach(async () => {
  calls = []; fail = {}; said = []
  saved = { a: 10, b: 10 }
  const call = (name, run) => async (arg) => {
    calls.push(arg === undefined ? [name] : [name, arg])
    if (fail[name]) throw new Error(`falla ${name}`)
    return run(arg)
  }
  edit = new AdvancedDraft({
    service: {
      AdvancedSettings: call('AdvancedSettings', () => Object.entries(saved).map(([key, value]) => setting(key, { value }))),
      SetAdvanced: call('SetAdvanced', (v) => Object.assign(saved, v)),
      ResetAdvanced: call('ResetAdvanced', (keys) => { for (const k of keys.length ? keys : Object.keys(saved)) saved[k] = 10 }),
    },
    t: es, say: (text, error = false) => said.push([text, error]),
  })
  await edit.load()
  calls = []
})
const item = (key) => edit.items.find((s) => s.key === key)

test('going back to the saved value is not a change, and nothing is sent', async () => {
  edit.set(item('a'), 7)
  assert.equal(edit.changes, 1)
  edit.set(item('a'), 10)
  assert.equal(edit.changes, 0)
  assert.equal(await edit.save(), true)
  assert.deepEqual([calls, said], [[], []])
})

test('the changed keys go together in one call', async () => {
  edit.set(item('b'), 8)
  edit.set(item('a'), 7)
  const first = edit.save()
  assert.equal(await edit.save(), false) // doble clic
  assert.equal(await first, true)
  assert.deepEqual(calls, [['SetAdvanced', { b: 8, a: 7 }]])
  assert.deepEqual([edit.changes, edit.saving, said], [0, false, [['Guardado', false]]])
})

test('a rejected save keeps the draft and tells why', async () => {
  fail = { SetAdvanced: true }
  edit.set(item('a'), 7)
  assert.equal(await edit.save(), false)
  assert.deepEqual(said, [['falla SetAdvanced', true]])
  assert.deepEqual([edit.changes, edit.value(item('a'))], [1, 7])
  fail = {}
  assert.equal(await edit.save(), true)
  assert.deepEqual([edit.changes, saved.a], [0, 7])
})

test('what was saved is no longer pending even if the catalog cannot be read again', async () => {
  fail = { AdvancedSettings: true }
  edit.set(item('a'), 7)
  assert.equal(await edit.save(), true)
  assert.deepEqual([edit.changes, edit.value(item('a')), edit.loadError, said], [0, 7, '', [['Guardado', false]]])
})

test('what is edited while saving stays pending', async () => {
  edit.set(item('a'), 7)
  const saving = edit.save()
  edit.set(item('a'), 9)
  edit.set(item('b'), 8)
  await saving
  assert.deepEqual([edit.changes, saved.a, edit.value(item('a')), edit.value(item('b'))], [2, 7, 9, 8])
})

test('restoring one key keeps the other edits; restoring all drops them', async () => {
  edit.set(item('a'), 7)
  await edit.save()
  edit.set(item('a'), 5)
  edit.set(item('b'), 8)
  await edit.reset(['a'])
  assert.deepEqual([edit.value(item('a')), edit.value(item('b')), edit.changes], [10, 8, 1])
  await edit.reset([])
  assert.deepEqual([edit.value(item('b')), edit.changes], [10, 0])
})

test('a rejected restore changes nothing', async () => {
  fail = { ResetAdvanced: true }
  edit.set(item('b'), 8)
  await assert.rejects(edit.reset([]), /falla ResetAdvanced/)
  assert.equal(edit.value(item('b')), 8)
})

test('discarding clears the draft', () => {
  edit.set(item('a'), 7)
  edit.discard()
  assert.deepEqual([edit.changes, edit.value(item('a'))], [0, 10])
})

test('a catalog that cannot be read is told', async () => {
  fail = { AdvancedSettings: true }
  await edit.load()
  assert.equal(edit.loadError, 'falla AdvancedSettings')
})
