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

/** Lets a few animation frames run: each is the next macrotask in tests (src/test/setup.ts). */
async function frames() {
  for (let i = 0; i < 4; i++) await new Promise((r) => setTimeout(r, 0))
}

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
    // The virtualizer scrolls on the next animation frames (a macrotask each in tests).
    await frames()
    await flushPromises()
    expect(document.getElementById(active())).not.toBeNull()
    await grid.trigger('keydown', { key: 'Home', ctrlKey: true })
    expect(active()).toMatch(/-r0-c0$/)
    expect(w.emitted('select')?.at(-1)).toEqual(['r0'])
    await grid.trigger('keydown', { key: 'Enter' })
    expect(w.emitted('activate')?.at(-1)).toEqual([rows[0]])
  })

  it('a click on the first row selects it when nothing is selected yet', async () => {
    const w = mount(OTable<Row>, {
      props: { rows: rows.slice(0, 5), columns, rowKey: (r: Row) => r.id, label: 'Rows' },
      global: testGlobal(),
      attachTo: document.body,
    })
    await flushPromises()
    await w.findAll('[role="gridcell"]')[0]?.trigger('click')
    expect(w.emitted('select')?.at(-1)).toEqual(['r0'])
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

  it('renders skeleton cells for null rows and marks them busy', async () => {
    const some: (Row | null)[] = [rows[0] as Row, null, rows[2] as Row]
    const w = mount(OTable<Row>, {
      props: { rows: some, columns, rowKey: (r: Row) => r.id, label: 'T' },
      attachTo: document.body,
      global: testGlobal(),
    })
    await flushPromises()
    const body = w.findAll('.o-table__body [role="row"]')
    expect(body).toHaveLength(3)
    expect(body[1]?.attributes('aria-busy')).toBe('true')
    expect(body[1]?.findAll('.o-table__placeholder')).toHaveLength(2)
    expect(body[0]?.attributes('aria-busy')).toBeUndefined()
    expect(body[0]?.text()).toContain('Row 0')
  })

  it('emits range for the visible rows after scrolling', async () => {
    const w = mount(OTable<Row>, {
      props: {
        rows: rows.slice(0, 10_000),
        columns,
        rowKey: (r: Row) => r.id,
        label: 'T',
        rowHeight: ROW,
      },
      attachTo: document.body,
      global: testGlobal(),
    })
    await flushPromises()
    const first = w.emitted('range')?.at(-1) as [number, number] | undefined
    expect(first?.[0]).toBe(0)
    const scroller = w.get('.o-table__scroller').element as HTMLElement
    scroller.scrollTop = 5000 * ROW
    scroller.dispatchEvent(new Event('scroll'))
    await frames()
    await flushPromises()
    const [start, end] = w.emitted('range')?.at(-1) as [number, number]
    expect(start).toBeLessThanOrEqual(5000)
    expect(end).toBeGreaterThanOrEqual(5000)
  })

  it('UX-DESIGN-SYSTEM-AC18: 100,000 placeholder rows still render a bounded number', async () => {
    const empty: (Row | null)[] = Array.from({ length: 100_000 }, () => null)
    const w = mount(OTable<Row>, {
      props: { rows: empty, columns, rowKey: (r: Row) => r.id, label: 'T', rowHeight: ROW },
      attachTo: document.body,
      global: testGlobal(),
    })
    await flushPromises()
    const rendered = w.findAll('.o-table__body [role="row"]').length
    expect(rendered).toBeGreaterThan(1)
    expect(rendered).toBeLessThanOrEqual(Math.ceil(VIEWPORT / ROW) + 2 * 8)
  })

  it('scrollToIndex moves the active row without emitting select', async () => {
    const w = mount(OTable<Row>, {
      props: {
        rows: rows.slice(0, 1000),
        columns,
        rowKey: (r: Row) => r.id,
        label: 'T',
        rowHeight: ROW,
      },
      attachTo: document.body,
      global: testGlobal(),
    })
    await flushPromises()
    ;(w.vm as unknown as { scrollToIndex: (i: number) => void }).scrollToIndex(500)
    await flushPromises()
    expect(w.get('[role="grid"]').attributes('aria-activedescendant')).toMatch(/-r500-c0$/)
    expect(w.emitted('select')).toBeUndefined()
  })

  it('renders the editor slot in place of the editing row, full width', async () => {
    const w = mount(OTable<Row>, {
      props: {
        rows: rows.slice(0, 3),
        columns,
        rowKey: (r: Row) => r.id,
        label: 'T',
        editing: 'r1',
      },
      slots: { editor: '<input aria-label="Edit row" />' },
      attachTo: document.body,
      global: testGlobal(),
    })
    await flushPromises()
    const editRow = w.get('[data-index="1"]')
    const cells = editRow.findAll('[role="gridcell"]')
    expect(cells).toHaveLength(1)
    expect(cells[0]?.attributes('aria-colspan')).toBe('2')
    expect(editRow.find('input[aria-label="Edit row"]').exists()).toBe(true)
    expect(w.get('[data-index="0"]').findAll('[role="gridcell"]')).toHaveLength(2)
    w.unmount()
  })

  it('keyboard inside the editor slot does not move the grid or activate rows', async () => {
    const w = mount(OTable<Row>, {
      props: {
        rows: rows.slice(0, 3),
        columns,
        rowKey: (r: Row) => r.id,
        label: 'T',
        editing: 'r0',
      },
      slots: { editor: '<input aria-label="Edit row" />' },
      attachTo: document.body,
      global: testGlobal(),
    })
    await flushPromises()
    const grid = w.get('[role="grid"]')
    const before = grid.attributes('aria-activedescendant')
    const input = w.get('input[aria-label="Edit row"]')
    await input.trigger('keydown', { key: 'ArrowDown' })
    await input.trigger('keydown', { key: 'Enter' })
    await input.trigger('dblclick')
    expect(grid.attributes('aria-activedescendant')).toBe(before)
    expect(w.emitted('activate')).toBeUndefined()
    w.unmount()
  })

  it('columns with a minimum width make the grid scroll sideways instead of cutting', async () => {
    const sized: OColumn<Row>[] = [
      { id: 'name', header: 'Name', cell: (r) => r.name, minWidth: 'var(--o-space-9)' },
      { id: 'amount', header: 'Amount', cell: (r) => r.amount, width: 'var(--o-space-8)' },
    ]
    const w = mount(OTable<Row>, {
      props: { rows: rows.slice(0, 3), columns: sized, rowKey: (r: Row) => r.id, label: 'T' },
      attachTo: document.body,
      global: testGlobal(),
    })
    await flushPromises()
    const head = w.get('.o-table__row--head').element as HTMLElement
    expect(head.style.gridTemplateColumns).toBe('minmax(var(--o-space-9), 1fr) var(--o-space-8)')
    expect((w.get('.o-table__head').element as HTMLElement).style.minInlineSize).toBe(
      'calc(var(--o-space-9) + var(--o-space-8))',
    )
    expect((w.get('.o-table__spacer').element as HTMLElement).style.minInlineSize).toBe(
      'calc(var(--o-space-9) + var(--o-space-8))',
    )
  })
})
