import { cleanup, render, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'
import { announcement } from '@/shell/announce'
import { createOcashI18n } from '@/i18n'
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
        '<template #default="{ active }"><text data-testid="active">{{ active }}</text></template>',
    },
    global: { plugins: [createPinia(), createOcashI18n('en')] },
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
})
