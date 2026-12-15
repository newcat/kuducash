import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { testGlobal } from '@/test/global'
import KTable from './KTable.vue'
import type { KColumn } from './table'
import source from './KTable.vue?raw'
import { columns, frames, makeRows, ROW, stubTableLayout, VIEWPORT, type Row } from './testing'

const rows = makeRows(10_000)

beforeEach(() => {
  stubTableLayout(rows.length)
})
afterEach(() => {
  vi.restoreAllMocks()
  document.body.replaceChildren()
})

describe('KTable', () => {
  it('10,000 rows render a bounded number of row elements; keys move the active cell', async () => {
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
    expect(grid.attributes('aria-rowcount')).toBe('10001')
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
    expect(active()).toMatch(/-r9999-c1$/)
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

  it('a click on the first row selects it when nothing is selected yet', async () => {
    const w = mount(KTable<Row>, {
      props: { rows: rows.slice(0, 5), columns, rowKey: (r: Row) => r.id, label: 'Rows' },
      global: testGlobal(),
      attachTo: document.body,
    })
    await flushPromises()
    await w.findAll('[role="gridcell"]')[0]?.trigger('click')
    expect(w.emitted('select')?.at(-1)).toEqual(['r0'])
  })

  it('UX-PRINCIPLES-AC4: numeric columns are right-aligned and tabular', async () => {
    const w = mount(KTable<Row>, {
      props: { rows: rows.slice(0, 3), columns, rowKey: (r: Row) => r.id, label: 'T' },
      attachTo: document.body,
      global: testGlobal(),
    })
    await flushPromises()
    const numeric = w.findAll('.k-cell--numeric')
    expect(numeric.length).toBeGreaterThan(0)
    expect(numeric.every((c) => c.text().endsWith('.00') || c.text() === 'Amount')).toBe(true)
    const rule = /\.k-cell--numeric\s*\{([^}]*)\}/.exec(source)?.[1] ?? ''
    expect(rule).toContain('text-align: end')
    expect(rule).toContain('font-variant-numeric: var(--k-font-numeric)')
  })

  it('an empty table still has its header', async () => {
    const w = mount(KTable<Row>, {
      props: { rows: [], columns, rowKey: (r: Row) => r.id, label: 'T' },
      global: testGlobal(),
    })
    await flushPromises()
    expect(w.findAll('[role="columnheader"]').map((h) => h.text())).toEqual(['Name', 'Amount'])
  })

  it('renders skeleton cells for null rows and marks them busy', async () => {
    const some: (Row | null)[] = [rows[0] as Row, null, rows[2] as Row]
    const w = mount(KTable<Row>, {
      props: { rows: some, columns, rowKey: (r: Row) => r.id, label: 'T' },
      attachTo: document.body,
      global: testGlobal(),
    })
    await flushPromises()
    const body = w.findAll('.k-table__body [role="row"]')
    expect(body).toHaveLength(3)
    expect(body[1]?.attributes('aria-busy')).toBe('true')
    expect(body[1]?.findAll('.k-table__placeholder')).toHaveLength(2)
    expect(body[0]?.attributes('aria-busy')).toBeUndefined()
    expect(body[0]?.text()).toContain('Row 0')
  })

  it('emits range for the visible rows after scrolling', async () => {
    const w = mount(KTable<Row>, {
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
    const scroller = w.get('.k-table__scroller').element as HTMLElement
    scroller.scrollTop = 5000 * ROW
    scroller.dispatchEvent(new Event('scroll'))
    await frames()
    await flushPromises()
    const [start, end] = w.emitted('range')?.at(-1) as [number, number]
    expect(start).toBeLessThanOrEqual(5000)
    expect(end).toBeGreaterThanOrEqual(5000)
  })

  it('scrollToIndex moves the active row without emitting select', async () => {
    const w = mount(KTable<Row>, {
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
    const w = mount(KTable<Row>, {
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
    const w = mount(KTable<Row>, {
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
    const sized: KColumn<Row>[] = [
      { id: 'name', header: 'Name', cell: (r) => r.name, minWidth: 'var(--k-space-9)' },
      { id: 'amount', header: 'Amount', cell: (r) => r.amount, width: 'var(--k-space-8)' },
    ]
    const w = mount(KTable<Row>, {
      props: { rows: rows.slice(0, 3), columns: sized, rowKey: (r: Row) => r.id, label: 'T' },
      attachTo: document.body,
      global: testGlobal(),
    })
    await flushPromises()
    const head = w.get('.k-table__row--head').element as HTMLElement
    expect(head.style.gridTemplateColumns).toBe('minmax(var(--k-space-9), 1fr) var(--k-space-8)')
    expect((w.get('.k-table__head').element as HTMLElement).style.minInlineSize).toBe(
      'calc(var(--k-space-9) + var(--k-space-8))',
    )
    expect((w.get('.k-table__spacer').element as HTMLElement).style.minInlineSize).toBe(
      'calc(var(--k-space-9) + var(--k-space-8))',
    )
  })

  describe('multiple selection', () => {
    const mountMultiple = async (selectedKeys = new Set<string>()) => {
      const w = mount(KTable<Row>, {
        props: {
          rows: rows.slice(0, 8),
          columns,
          rowKey: (r: Row) => r.id,
          label: 'Rows',
          rowHeight: ROW,
          selection: 'multiple' as const,
          selectedKeys,
          'onUpdate:selectedKeys': (keys: ReadonlySet<string>) =>
            w.setProps({ selectedKeys: keys }),
        },
        attachTo: document.body,
        global: testGlobal(),
      })
      await flushPromises()
      return w
    }
    const keys = (w: Awaited<ReturnType<typeof mountMultiple>>) =>
      (w.emitted('update:selectedKeys')?.at(-1)?.[0] as ReadonlySet<string> | undefined) ??
      new Set<string>()
    const selectedRows = (w: Awaited<ReturnType<typeof mountMultiple>>) =>
      w.findAll('[role="row"][aria-selected="true"]').map((r) => r.attributes('data-index'))

    it('multiple_selection_keys: Space toggles, Shift+arrows extend, plain arrows select one', async () => {
      const w = await mountMultiple()
      const grid = w.get('[role="grid"]')
      expect(grid.attributes('aria-multiselectable')).toBe('true')
      await grid.trigger('keydown', { key: ' ' })
      expect([...keys(w)]).toEqual(['r0'])
      await grid.trigger('keydown', { key: 'ArrowDown', shiftKey: true })
      await grid.trigger('keydown', { key: 'ArrowDown', shiftKey: true })
      expect([...keys(w)].sort()).toEqual(['r0', 'r1', 'r2'])
      expect(selectedRows(w)).toEqual(['0', '1', '2'])
      // Shift+arrow back shrinks the range to the anchor.
      await grid.trigger('keydown', { key: 'ArrowUp', shiftKey: true })
      expect([...keys(w)].sort()).toEqual(['r0', 'r1'])
      // A plain arrow collapses to the row moved to.
      await grid.trigger('keydown', { key: 'ArrowDown' })
      expect([...keys(w)]).toEqual(['r2'])
      // Space toggles the active row off and on again.
      await grid.trigger('keydown', { key: ' ' })
      expect([...keys(w)]).toEqual([])
      await grid.trigger('keydown', { key: ' ' })
      expect([...keys(w)]).toEqual(['r2'])
    })

    it('multiple_selection_keys: Ctrl+click and Cmd+click toggle a row; a plain click selects only that row', async () => {
      const w = await mountMultiple()
      const cell = (row: number) =>
        w.get(`[role="row"][data-index="${String(row)}"] [role="gridcell"]`)
      await cell(1).trigger('click')
      expect([...keys(w)]).toEqual(['r1'])
      await cell(3).trigger('click', { ctrlKey: true })
      expect([...keys(w)].sort()).toEqual(['r1', 'r3'])
      await cell(4).trigger('click', { metaKey: true })
      expect([...keys(w)].sort()).toEqual(['r1', 'r3', 'r4'])
      await cell(3).trigger('click', { ctrlKey: true })
      expect([...keys(w)].sort()).toEqual(['r1', 'r4'])
      await cell(6).trigger('click')
      expect([...keys(w)]).toEqual(['r6'])
    })

    it('a right-click inside the selection keeps it; outside it selects that row', async () => {
      const w = await mountMultiple(new Set(['r1', 'r2']))
      const cell = (row: number) =>
        w.get(`[role="row"][data-index="${String(row)}"] [role="gridcell"]`)
      await cell(2).trigger('contextmenu')
      expect(w.emitted('update:selectedKeys')).toBeUndefined()
      await cell(5).trigger('contextmenu')
      expect([...keys(w)]).toEqual(['r5'])
    })

    it('single selection stays the default: no aria-multiselectable, Space does nothing', async () => {
      const w = mount(KTable<Row>, {
        props: { rows: rows.slice(0, 4), columns, rowKey: (r: Row) => r.id, label: 'Rows' },
        attachTo: document.body,
        global: testGlobal(),
      })
      await flushPromises()
      const grid = w.get('[role="grid"]')
      expect(grid.attributes('aria-multiselectable')).toBeUndefined()
      await grid.trigger('keydown', { key: ' ' })
      expect(w.emitted('update:selectedKeys')).toBeUndefined()
    })
  })

  describe('sortable headers (FEAT-SEARCH 4.6)', () => {
    const sortable: KColumn<Row>[] = columns.map((c) => ({ ...c, sortable: c.id === 'name' }))
    const mountSortable = (sort?: { column: string; descending: boolean } | null) =>
      mount(KTable<Row>, {
        props: {
          rows: rows.slice(0, 5),
          columns: sortable,
          rowKey: (r: Row) => r.id,
          label: 'Rows',
          ...(sort === undefined ? {} : { sort }),
        },
        global: testGlobal(),
        attachTo: document.body,
      })

    it('a sortable header is a button with aria-sort', async () => {
      const w = mountSortable()
      const [name, amount] = w.findAll('[role="columnheader"]')
      expect(name?.attributes('aria-sort')).toBe('none')
      expect(name?.find('button[type="button"]').text()).toBe('Name')
      expect(amount?.attributes('aria-sort')).toBeUndefined()
      await w.setProps({ sort: { column: 'name', descending: false } })
      expect(w.findAll('[role="columnheader"]')[0]?.attributes('aria-sort')).toBe('ascending')
      await w.setProps({ sort: { column: 'name', descending: true } })
      expect(w.findAll('[role="columnheader"]')[0]?.attributes('aria-sort')).toBe('descending')
      await w.setProps({ sort: { column: 'amount', descending: true } })
      expect(w.findAll('[role="columnheader"]')[0]?.attributes('aria-sort')).toBe('none')
    })

    it('click and Enter emit sort with the column id', async () => {
      const w = mountSortable()
      const button = w.get('[role="columnheader"] button')
      await button.trigger('click')
      expect(w.emitted('sort')).toEqual([['name']])
      // Enter on a header button is the button's own (a click), not the grid's row activation.
      await button.trigger('keydown', { key: 'Enter' })
      expect(w.emitted('activate')).toBeUndefined()
    })

    it('headers without sortable stay plain text', () => {
      const w = mount(KTable<Row>, {
        props: { rows: rows.slice(0, 5), columns, rowKey: (r: Row) => r.id, label: 'Rows' },
        global: testGlobal(),
      })
      const heads = w.findAll('[role="columnheader"]')
      expect(heads.map((h) => h.text())).toEqual(['Name', 'Amount'])
      expect(w.find('[role="columnheader"] button').exists()).toBe(false)
      expect(heads.some((h) => h.attributes('aria-sort') !== undefined)).toBe(false)
    })
  })
})
