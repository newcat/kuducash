import { cleanup, render, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'
import { announcement } from '@/shell/announce'
import { createKuduCashI18n } from '@/i18n'
import ChartFrame from './ChartFrame.vue'

const items = [
  { id: 'a', text: 'Nov 2026: €3,000.00', activatable: true },
  { id: 'b', text: 'Dec 2026 so far: €3,200.00', activatable: false },
  { id: 'c', text: 'Jan 2027: €1.00', activatable: true },
]

function mount(extra: Record<string, unknown> = {}) {
  return render(ChartFrame, {
    props: {
      name: 'Net worth, Jan 2026 to Dec 2026',
      summary: 'Net worth is €2,900.00.',
      items,
      ...extra,
    },
    slots: {
      default:
        '<template #default="{ active, focused }"><text data-testid="active">{{ active }}</text><text data-testid="focused">{{ focused }}</text></template>',
    },
    global: { plugins: [createPinia(), createKuduCashI18n('en')] },
  })
}
const settle = () => new Promise((r) => setTimeout(r, 0))

describe('ChartFrame', () => {
  afterEach(cleanup)

  it('has accessible name and summary', () => {
    mount()
    const g = screen.getByRole('group', { name: 'Net worth, Jan 2026 to Dec 2026' })
    expect(g.getAttribute('aria-roledescription')).toBe('chart')
    const summary = document.getElementById(g.getAttribute('aria-describedby') as string)
    expect(summary?.textContent).toBe('Net worth is €2,900.00.')
  })

  it('has one tab stop', () => {
    const { container } = mount()
    const stops = container.querySelectorAll('[tabindex]:not([tabindex="-1"])')
    expect(stops).toHaveLength(1)
  })

  it('FEAT-REPORTS-BASIC-AC14: arrow keys move and announce', async () => {
    const user = userEvent.setup()
    mount()
    await user.tab()
    expect(screen.getByTestId('active').textContent).toBe('0')
    await user.keyboard('{ArrowRight}')
    await settle()
    expect(screen.getByTestId('active').textContent).toBe('1')
    expect(announcement.value).toBe('Dec 2026 so far: €3,200.00')
    await user.keyboard('{ArrowRight}{ArrowRight}')
    expect(screen.getByTestId('active').textContent).toBe('2')
    await user.keyboard('{ArrowLeft}')
    expect(screen.getByTestId('active').textContent).toBe('1')
  })

  it('moves with up and down only for ranked bars', async () => {
    const user = userEvent.setup()
    mount()
    await user.tab()
    await user.keyboard('{ArrowDown}')
    expect(screen.getByTestId('active').textContent).toBe('0')
  })

  it('moves with up and down for ranked bars', async () => {
    const user = userEvent.setup()
    mount({ ranked: true })
    await user.tab()
    await user.keyboard('{ArrowDown}')
    expect(screen.getByTestId('active').textContent).toBe('1')
    await user.keyboard('{ArrowUp}')
    expect(screen.getByTestId('active').textContent).toBe('0')
  })

  it('FEAT-REPORTS-BASIC-AC14: Enter activates only activatable items', async () => {
    const user = userEvent.setup()
    const view = mount()
    await user.tab()
    await user.keyboard('{Enter}')
    await user.keyboard('{ArrowRight}{Enter}')
    await user.keyboard('{ArrowRight}{Enter}')
    expect(view.emitted().activate).toEqual([['a'], ['c']])
  })

  it('FEAT-REPORTS-BASIC-AC14: forced-colours patterns defined', () => {
    const { container } = mount()
    const patterns = container.querySelectorAll('svg defs pattern')
    expect(patterns).toHaveLength(8)
    expect(new Set([...patterns].map((p) => p.id)).size).toBe(8)
  })

  it('the focus mark follows real focus and disappears on blur', async () => {
    const user = userEvent.setup()
    mount()
    expect(screen.getByTestId('focused').textContent).toBe('false')
    await user.tab()
    expect(screen.getByTestId('focused').textContent).toBe('true')
    await user.tab()
    await settle()
    expect(screen.getByTestId('focused').textContent).toBe('false')
  })

  it('clamps the active point when fewer items arrive, and resets with none', async () => {
    const user = userEvent.setup()
    const view = mount()
    await user.tab()
    await user.keyboard('{End}')
    expect(screen.getByTestId('active').textContent).toBe('2')
    await view.rerender({ items: items.slice(0, 2) })
    expect(screen.getByTestId('active').textContent).toBe('1')
    await view.rerender({ items: [] })
    expect(screen.getByTestId('active').textContent).toBe('-1')
  })
})
