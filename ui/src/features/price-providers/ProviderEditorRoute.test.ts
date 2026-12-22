import { cleanup, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it } from 'vitest'
import { resetToasts } from '@/design-system/components/toast'
import { mountShell, openBookHandlers, settle } from '@/test/shell'
import { provider } from './testing'

// The editor across navigations (final review I3): the router keeps a view's instance when
// only the path changes, so these tests go through the shell's router view.

afterEach(() => {
  cleanup()
  resetToasts()
})

const field = (name: string) => screen.getByRole<HTMLTextAreaElement>('textbox', { name })

const NAMES: Record<string, string> = { 'pp-a': 'Bank A', 'pp-b': 'Bank B', 'pp-new': 'My bank' }

function handlers() {
  return openBookHandlers({
    get_price_provider: (r: { id: string }) => provider({ id: r.id, name: NAMES[r.id] ?? '' }),
    create_price_provider: () => provider({ id: 'pp-new', name: 'My bank' }),
    update_price_provider: (r: { id: string; draft: { name: string } }) =>
      provider({ ...r.draft, id: r.id }),
  })
}

describe('Provider editor across navigations', () => {
  it('FEAT-PRICE-PROVIDERS-AC1: after creating a provider, the next Save updates it', async () => {
    const m = await mountShell({ path: '/settings/price-providers/new', handlers: handlers() })
    await userEvent.type(field('Name'), 'My bank')
    await userEvent.type(field('Allowed hosts'), 'api.mybank.example')
    await userEvent.click(screen.getByRole('button', { name: 'Save' }))
    await settle()
    expect(m.router.currentRoute.value.path).toBe('/settings/price-providers/pp-new')

    await userEvent.type(field('Name'), ' 2')
    await userEvent.click(screen.getByRole('button', { name: 'Save' }))
    await settle()
    const names = m.client.calls.map((c) => c.name)
    expect(names.filter((n) => n === 'create_price_provider')).toHaveLength(1)
    expect(m.client.calls.find((c) => c.name === 'update_price_provider')?.request).toMatchObject({
      id: 'pp-new',
      draft: { name: 'My bank 2' },
    })
  })

  it('going from one provider to another shows the other one', async () => {
    const m = await mountShell({ path: '/settings/price-providers/pp-a', handlers: handlers() })
    expect(field('Name').value).toBe('Bank A')
    await m.router.push('/settings/price-providers/pp-b')
    await settle()
    expect(field('Name').value).toBe('Bank B')
  })
})
