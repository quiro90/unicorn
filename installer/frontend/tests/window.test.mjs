import assert from 'node:assert/strict'
import { test } from 'node:test'
import { modules } from './modules.mjs'

const [selection, { formats, monogram, percent }, { pages, sections }] = await modules(
  '/src/lib/selection.ts', '/src/lib/format.ts', '/src/lib/navigation.ts')
const { agentsDiffer, apiDiffers, chosenProfiles, draftFrom, emptyDraft, requestFrom } = selection

const provider = (name, configured, o = {}) => ({ name, configured, model: '', url: '', ...o })
const state = {
  clients: [
    { name: 'Claude Code', selected: true, profiles: [{ path: '/a', selected: true }, { path: '/b', selected: false }] },
    { name: 'Codex', selected: false, profiles: [{ path: '/c', selected: true }] },
    { name: 'Cursor', selected: true, profiles: null },
  ],
  providers: [provider('openai', true, { model: 'm' }), provider('gemini', true), provider('brave', false)],
  shortcuts: { menu: true, desktop: false },
}

test('the pages keep the order of Ctrl+1…8 and have both names', () => {
  assert.deepEqual(pages, ['home', 'agents', 'api', 'stats', 'memory', 'installed', 'settings', 'advanced'])
  for (const page of pages) assert.equal(new Set(sections[page].label).size, 2, page)
})

test('what comes from the state is not a change', () => {
  const draft = draftFrom(state)
  assert.deepEqual([agentsDiffer(state, draft), apiDiffers(state, draft)], [false, false])
  draft.shortcuts.desktop = true
  assert.equal(state.shortcuts.desktop, false)
})

test('clients and profiles change the agents; order, keys and models change the API', () => {
  const differs = (change) => {
    const draft = draftFrom(state)
    change(draft)
    return [agentsDiffer(state, draft), apiDiffers(state, draft)]
  }
  assert.deepEqual(differs((d) => d.clients.delete('Cursor')), [true, false])
  assert.deepEqual(differs((d) => d.profiles.get('Claude Code').add('/b')), [true, false])
  assert.deepEqual(differs((d) => (d.priority = ['gemini', 'openai', 'brave'])), [false, true])
  assert.deepEqual(differs((d) => (d.priority = ['brave', 'openai', 'gemini'])), [false, false]) // brave no está activo
  assert.deepEqual(differs((d) => d.keys.set('openai', 'k')), [false, true])
  assert.deepEqual(differs((d) => d.keys.set('openai', '  ')), [false, false])
  assert.deepEqual(differs((d) => (d.choices.get('openai').model = '')), [false, true])
})

test('the request removes only what was configured and unchecked', () => {
  const draft = draftFrom(state)
  draft.providers.delete('openai')
  draft.providers.add('brave')
  draft.keys.set('brave', 'k')
  draft.reuse.set('brave', 'otra')
  draft.priority = ['brave', 'openai', 'gemini']
  assert.deepEqual(requestFrom(state, draft, 'en'), {
    language: 'en',
    clients: ['Claude Code', 'Cursor'],
    profiles: { 'Claude Code': ['/a'], Codex: ['/c'] },
    providers: [{ name: 'brave', reuseFrom: 'otra', key: 'k', model: '', url: '' }, { name: 'gemini', reuseFrom: '', key: '', model: '', url: '' }],
    remove: ['openai'],
    shortcuts: { menu: true, desktop: false },
  })
  assert.deepEqual(chosenProfiles(draft), ['/a']) // Codex no está marcado
  assert.deepEqual(requestFrom(null, emptyDraft(), 'es').remove, [])
})

test('numbers follow the language at each call', () => {
  let lang = 'es'
  const fmt = formats(() => lang)
  assert.deepEqual([fmt.num(12345), fmt.mb(1048576 * 1234.6), fmt.date(0)], ['12.345', '1.235 MB', '—'])
  lang = 'en'
  assert.equal(fmt.num(12345), '12,345')
  assert.deepEqual([fmt.ms(999), fmt.ms(1000)], ['999 ms', '1.0 s'])
})

test('progress is capped and names get two letters', () => {
  assert.deepEqual([null, { progress: null }, { progress: { done: 1, total: 0 } }, { progress: { done: 1, total: 3 } }, { progress: { done: 9, total: 3 } }].map(percent), [0, 0, 0, 33, 100])
  assert.deepEqual(['Claude Code', 'Codex', 'Grok (xAI)'].map(monogram), ['CC', 'CO', 'GR'])
})
