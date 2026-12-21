import { cleanup, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'

async function palette() {
  await userEvent.keyboard('{Control>}k{/Control}')
  await settle()
  const dialog = screen.getByRole('dialog', { name: 'Command palette' })
  return (id: string) => dialog.querySelector(`[data-palette-id="command:${id}"]`)
}

describe('prices commands', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('FEAT-PRICES-AC14: the palette lists prices.open and prices.add', async () => {
    await mountShell({ path: '/overview', handlers: openBookHandlers() })
    const item = await palette()
    expect(item('prices.open')?.textContent).toContain('Update prices')
    expect(item('prices.open')?.textContent).toContain('G then P')
    expect(item('prices.add')?.textContent).toContain('Add a price…')
    expect(item('prices.fetch')?.textContent).toContain('Fetch prices')
  })

  it('G then P opens Update prices', async () => {
    const { router } = await mountShell({ path: '/overview', handlers: openBookHandlers() })
    await userEvent.keyboard('gp')
    await settle()
    expect(router.currentRoute.value.path).toBe('/prices')
  })

  it('the book menu lists Update prices after Show book history', async () => {
    const { router } = await mountShell({ path: '/overview', handlers: openBookHandlers() })
    await userEvent.click(screen.getByRole('button', { name: /Household/ }))
    await settle()
    const items = screen.getAllByRole('menuitem').map((e) => e.textContent)
    const at = (label: string) => items.findIndex((t) => t.startsWith(label))
    expect(at('Update prices')).toBe(at('Show book history') + 1)
    await userEvent.click(screen.getByRole('menuitem', { name: /^Update prices/ }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/prices')
  })
})
