/** Shared fixtures of OTable's tests (table.test.ts and table.perf.ts). */
import { vi } from 'vitest'
import type { OColumn } from './table'

export interface Row {
  id: string
  name: string
  amount: string
}

export const makeRows = (n: number): Row[] =>
  Array.from({ length: n }, (_, i) => ({
    id: `r${String(i)}`,
    name: `Row ${String(i)}`,
    amount: `${String(i)}.00`,
  }))

export const columns: OColumn<Row>[] = [
  { id: 'name', header: 'Name', cell: (r) => r.name },
  { id: 'amount', header: 'Amount', cell: (r) => r.amount, numeric: true },
]

/** Lets a few animation frames run: each is the next macrotask in tests (src/test/setup.ts). */
export async function frames() {
  for (let i = 0; i < 4; i++) await new Promise((r) => setTimeout(r, 0))
}

export const VIEWPORT = 400
export const ROW = 36

/** jsdom has no layout: gives the scroller a viewport and every row its height. */
export function stubTableLayout(rowCount: number) {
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
    return this.classList.contains('o-table__scroller') ? rowCount * ROW : ROW
  })
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(function (
    this: HTMLElement,
  ) {
    return this.classList.contains('o-table__scroller') ? VIEWPORT : ROW
  })
}
