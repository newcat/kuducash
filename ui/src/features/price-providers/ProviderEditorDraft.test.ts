import { cleanup, screen } from '@testing-library/vue'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { useCommandRegistry } from '@/commands/registry'
import { resetToasts } from '@/design-system/components/toast'
import { discardRequest } from '@/shell/session'
import { useDraftsStore } from '@/stores/drafts'
import { mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'

let restore: () => void = () => undefined
beforeEach(() => {
  localStorage.clear()
  restore = stubLayout()
})
afterEach(() => {
  discardRequest.value?.answer(false)
  cleanup()
  resetToasts()
  restore()
})

describe('Provider editor drafts and locking', () => {
  it('FEAT-PRICE-PROVIDERS-AC19: locking with an unsaved provider asks, naming it', async () => {
    await mountShell({
      path: '/settings',
      handlers: openBookHandlers({ lock: () => ({}) }),
    })
    // What the editor keeps while it has unsaved changes.
    useDraftsStore().put({
      route: '/settings/price-providers/pp-bank',
      accountId: null,
      accountName: null,
      data: { name: 'My bank', hosts: 'api.mybank.example', source: 'function fetch() end' },
    })
    void useCommandRegistry().byId('book.lock')?.run()
    await settle()
    const dialog = screen.getByRole('alertdialog', {
      name: 'Discard your unsaved changes to the provider "My bank"?',
    })
    expect(dialog.textContent).toContain("aren't kept and can't be undone")
  })

  it('a new provider without a name is asked about without one', async () => {
    await mountShell({ path: '/settings', handlers: openBookHandlers({ lock: () => ({}) }) })
    useDraftsStore().put({
      route: '/settings/price-providers/new',
      accountId: null,
      accountName: null,
      data: { name: '  ', hosts: '', source: 'x' },
    })
    void useCommandRegistry().byId('book.lock')?.run()
    await settle()
    expect(
      screen.getByRole('alertdialog', { name: 'Discard your unsaved new provider?' }),
    ).toBeTruthy()
  })
})
