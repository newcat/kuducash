import { cleanup, render } from '@testing-library/vue'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import en from '@/i18n/locales/en.json'
import ColumnChart from './ColumnChart.vue'

const buckets = [
  { first: '2026-10-01', last: '2026-10-31', so_far: false, whole: true },
  { first: '2026-11-01', last: '2026-11-30', so_far: false, whole: true },
]

function draw(stacked: boolean) {
  return render(ColumnChart, {
    props: {
      buckets,
      kind: 'month',
      series: [
        { name: 'A', colour: 1, values: ['100.00', '50.00'] },
        { name: 'B', colour: 2, values: ['100.00', '0.00'] },
      ],
      stacked,
      itemText: (b: number, s: number) => `${String(b)}-${String(s)}`,
      activatable: () => true,
      incomplete: () => false,
      marked: () => false,
      title: () => 'T',
      footer: () => '',
      format: (a: string) => a,
      width: 640,
      height: 320,
      active: -1,
      focused: false,
      patternId: (i: number) => `p${String(i)}`,
    },
    global: {
      plugins: [createPinia(), createI18n({ legacy: false, locale: 'en', messages: { en } })],
    },
    container: document.body.appendChild(
      document.createElementNS('http://www.w3.org/2000/svg', 'svg'),
    ),
  })
}
const bars = () => [...document.querySelectorAll('rect.o-column__bar--click')]
// A pixel coordinate, not an amount.
// eslint-disable-next-line no-restricted-syntax
const attr = (el: Element | undefined, n: string) => Number(el?.getAttribute(n))

describe('ColumnChart', () => {
  afterEach(cleanup)

  it('grouped: the bars of a bucket stand side by side on one baseline', () => {
    draw(false)
    const [a, b] = bars()
    expect(a?.getAttribute('x')).not.toBe(b?.getAttribute('x'))
    expect(attr(a, 'y') + attr(a, 'height')).toBeCloseTo(attr(b, 'y') + attr(b, 'height'))
  })

  it('stacked: the segments of a bucket share one column and sit on top of each other', () => {
    draw(true)
    const [a, b] = bars()
    expect(a?.getAttribute('x')).toBe(b?.getAttribute('x'))
    // B starts where A ends.
    expect(attr(b, 'y') + attr(b, 'height')).toBeCloseTo(attr(a, 'y'))
  })

  it('emits the bucket and series of a clicked bar', () => {
    const view = draw(false)
    ;(bars()[3] as Element).dispatchEvent(new MouseEvent('click', { bubbles: true }))
    expect(view.emitted().activate).toEqual([[1, 1]])
  })
})
