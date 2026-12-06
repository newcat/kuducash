import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { testGlobal } from '@/test/global'
import type { OColumn } from './table'
import OTable from './OTable.vue'
import source from './OTable.vue?raw'

interface Row {
  id: string
  name: string
  amount: string
}

const rows: Row[] = Array.from({ length: 100_000 }, (_, i) => ({
  id: `r${String(i)}`,
  name: `Row ${String(i)}`,
  amount: `${String(i)}.00`,
}))
const columns: OColumn<Row>[] = [
  { id: 'name', header: 'Name', cell: (r) => r.name },
  { id: 'amount', header: 'Amount', cell: (r) => r.amount, numeric: true },
]

const VIEWPORT = 400
const ROW = 36

beforeEach(() => {
  // jsdom has no layout: give the scroller a viewport and every row its height.
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (
    this: HTMLElement,
  ) {
    const h = this.classList.contains('o-table__scroller') ? VIEWPORT : ROW
    return {
      x: 0,
      y: 0,
      top: 0,
      left: 0,
      bottom: h,
      right: 800,
      width: 800,
      height: h,
      toJSON: () => ({}),
    }
  })
  vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockImplementation(function (
    this: HTMLElement,
  ) {
    return this.classList.contains('o-table__scroller') ? VIEWPORT : ROW
  })
  vi.spyOn(Element.prototype, 'scrollHeight', 'get').mockImplementation(function (this: Element) {
    return this.classList.contains('o-table__scroller') ? rows.length * ROW : ROW
  })
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(function (
    this: HTMLElement,
  ) {
    return this.classList.contains('o-table__scroller') ? VIEWPORT : ROW
  })
})
afterEach(() => {
  vi.restoreAllMocks()
  document.body.replaceChildren()
})

describe('OTable', () => {
  it('UX-DESIGN-SYSTEM-AC18: 100,000 rows render a bounded number of row elements; keys move the active cell', async () => {
    const w = mount(OTable<Row>, {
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
    // The virtualizer scrolls on the next animation frames.
    await new Promise((r) => setTimeout(r, 100))
    await flushPromises()
    expect(document.getElementById(active())).not.toBeNull()
    await grid.trigger('keydown', { key: 'Home', ctrlKey: true })
    expect(active()).toMatch(/-r0-c0$/)
    expect(w.emitted('select')?.at(-1)).toEqual(['r0'])
    await grid.trigger('keydown', { key: 'Enter' })
    expect(w.emitted('activate')?.at(-1)).toEqual([rows[0]])
  })

  it('UX-PRINCIPLES-AC4: numeric columns are right-aligned and tabular', async () => {
    const w = mount(OTable<Row>, {
      props: { rows: rows.slice(0, 3), columns, rowKey: (r: Row) => r.id, label: 'T' },
      attachTo: document.body,
      global: testGlobal(),
    })
    await flushPromises()
    const numeric = w.findAll('.o-cell--numeric')
    expect(numeric.length).toBeGreaterThan(0)
    expect(numeric.every((c) => c.text().endsWith('.00') || c.text() === 'Amount')).toBe(true)
    const rule = /\.o-cell--numeric\s*\{([^}]*)\}/.exec(source)?.[1] ?? ''
    expect(rule).toContain('text-align: end')
    expect(rule).toContain('font-variant-numeric: var(--o-font-numeric)')
  })

  it('an empty table still has its header', async () => {
    const w = mount(OTable<Row>, {
      props: { rows: [], columns, rowKey: (r: Row) => r.id, label: 'T' },
      global: testGlobal(),
    })
    await flushPromises()
    expect(w.findAll('[role="columnheader"]').map((h) => h.text())).toEqual(['Name', 'Amount'])
  })
})
