/**
 * @vitest-environment jsdom
 *
 * KTable at 100,000 rows (UX-DESIGN-SYSTEM-AC18), run by `just perf`, not by `just check`
 * (NFR-PERFORMANCE 4.1, the maintainer's choice in M7b).
 */
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { testGlobal } from '@/test/global'
import KTable from './KTable.vue'
import { columns, frames, makeRows, ROW, stubTableLayout, VIEWPORT, type Row } from './testing'

const rows = makeRows(100_000)

beforeEach(() => {
  stubTableLayout(rows.length)
})
afterEach(() => {
  vi.restoreAllMocks()
  document.body.replaceChildren()
})

describe('KTable at scale', () => {
  it('UX-DESIGN-SYSTEM-AC18: 100,000 rows render a bounded number of row elements; keys move the active cell', async () => {
    const w = mount(KTable<Row>, {
      props: { rows, columns, rowKey: (r: Row) => r.id, label: 'Transactions', rowHeight: ROW },
      attachTo: document.body,
      global: testGlobal(),
    })
    await flushPromises()
    const rendered = w.findAll('[role="row"]').length
    expect(rendered).toBeGreaterThan(1)
    expect(rendered).toBeLessThanOrEqual(Math.ceil(VIEWPORT / ROW) + 2 * 8 + 1)
    const grid = w.get('[role="grid"]')
    expect(grid.attributes('aria-rowcount')).toBe('100001')
    const active = () => grid.attributes('aria-activedescendant') ?? ''
    expect(active()).toMatch(/-r0-c0$/)
    await grid.trigger('keydown', { key: 'End' })
    expect(active()).toMatch(/-r0-c1$/)
    await grid.trigger('keydown', { key: 'ArrowDown' })
    expect(active()).toMatch(/-r1-c1$/)
    await grid.trigger('keydown', { key: 'Home' })
    expect(active()).toMatch(/-r1-c0$/)
    await grid.trigger('keydown', { key: 'PageDown' })
    expect(active()).toMatch(new RegExp(`-r${String(1 + Math.floor(VIEWPORT / ROW))}-c0$`))
    await grid.trigger('keydown', { key: 'End', ctrlKey: true })
    expect(active()).toMatch(/-r99999-c1$/)
    // The virtualizer scrolls on the next animation frames (a macrotask each in tests).
    await frames()
    await flushPromises()
    expect(document.getElementById(active())).not.toBeNull()
    await grid.trigger('keydown', { key: 'Home', ctrlKey: true })
    expect(active()).toMatch(/-r0-c0$/)
    expect(w.emitted('select')?.at(-1)).toEqual(['r0'])
    await grid.trigger('keydown', { key: 'Enter' })
    expect(w.emitted('activate')?.at(-1)).toEqual([rows[0], { column: null, line: null }])
  })

  it('UX-DESIGN-SYSTEM-AC18: 100,000 placeholder rows still render a bounded number', async () => {
    const empty: (Row | null)[] = Array.from({ length: 100_000 }, () => null)
    const w = mount(KTable<Row>, {
      props: { rows: empty, columns, rowKey: (r: Row) => r.id, label: 'T', rowHeight: ROW },
      attachTo: document.body,
      global: testGlobal(),
    })
    await flushPromises()
    const rendered = w.findAll('.k-table__body [role="row"]').length
    expect(rendered).toBeGreaterThan(1)
    expect(rendered).toBeLessThanOrEqual(Math.ceil(VIEWPORT / ROW) + 2 * 8)
  })
})
