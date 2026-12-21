import assert from 'node:assert/strict'
import { beforeEach, test } from 'node:test'
import { modules } from './modules.mjs'

const [{ ProjectSelection }] = await modules('/src/lib/projects.svelte.ts')

const roots = (list) => list.map((p) => p.root)
let projects, selection
beforeEach(() => {
  projects = [
    { root: 'C:\\web\\tienda', excluded: false },
    { root: 'C:\\web\\blog', excluded: true },
    { root: 'C:\\motor', excluded: false },
  ]
  selection = new ProjectSelection(() => projects)
})

test('select all only touches what the filter shows, and toggles it', () => {
  selection.toggle('C:\\motor')
  selection.query = 'web'
  selection.toggleVisible()
  assert.equal(selection.marked.length, 3)
  assert.ok(selection.allVisible)
  selection.toggleVisible()
  assert.deepEqual(roots(selection.marked), ['C:\\motor'])
})

test('one unselected row makes select all complete the selection', () => {
  selection.toggleVisible()
  selection.toggle('C:\\motor')
  assert.equal(selection.allVisible, false)
  selection.toggleVisible()
  assert.equal(selection.marked.length, 3)
})

test('a mix excludes only the missing ones; all excluded offers to include', () => {
  assert.deepEqual([selection.including, selection.switchable], [false, []])
  selection.toggleVisible()
  assert.equal(selection.including, false)
  assert.deepEqual(roots(selection.switchable), ['C:\\web\\tienda', 'C:\\motor'])
  selection.clear()
  selection.toggle('C:\\web\\blog')
  assert.equal(selection.including, true)
  assert.deepEqual(roots(selection.switchable), ['C:\\web\\blog'])
})

test('a filter without matches has nothing to select, and a project that is gone does not count', () => {
  selection.query = 'zzz'
  assert.equal(selection.allVisible, false)
  selection.query = ''
  selection.toggle('C:\\motor')
  projects = projects.slice(0, 2)
  assert.deepEqual(selection.marked, [])
})
