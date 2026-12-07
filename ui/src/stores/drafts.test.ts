import { cleanup, screen } from '@testing-library/vue'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { mountShell, settle, stubLayout } from '@/test/shell'
import { useDraftsStore } from './drafts'

const checkingDraft = {
  route: '/accounts/checking/new',
  accountId: 'checking',
  accountName: 'Checking',
  data: { payee: 'REWE Markt', amount: '-23.80' },
}

describe('drafts', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('UX-APP-SHELL-AC20: an account with a draft shows a Draft badge until it is discarded', async () => {
    await mountShell({ path: '/overview' })
    const row = () =>
      [...document.querySelectorAll('[role="treeitem"]')].find(
        (r) => r.querySelector('.account-tree__name')?.textContent === 'Checking',
      )
    expect(row()).toBeDefined()
    expect(row()?.textContent).not.toContain('Draft')
    const drafts = useDraftsStore()
    drafts.put(checkingDraft)
    await settle()
    expect(row()?.textContent).toContain('Draft')
    expect(screen.getAllByText('Draft')).toHaveLength(1)
    drafts.discard(checkingDraft.route)
    await settle()
    expect(row()?.textContent).not.toContain('Draft')
  })

  it('UX-PRINCIPLES-AC14 (infrastructure): a draft put on a route is returned unchanged after navigating away and back', async () => {
    const { router } = await mountShell({ path: '/accounts/checking' })
    const drafts = useDraftsStore()
    drafts.put(checkingDraft)
    await router.push('/overview')
    await settle()
    await router.push('/accounts/checking')
    await settle()
    expect(drafts.get(checkingDraft.route)).toEqual(checkingDraft)
  })

  it('counts drafts, lists their accounts, and is never written to storage', () => {
    setActivePinia(createPinia())
    const drafts = useDraftsStore()
    drafts.put(checkingDraft)
    drafts.put({ route: '/transfer', accountId: null, accountName: null, data: {} })
    expect(drafts.count).toBe(2)
    expect([...drafts.accountsWithDrafts]).toEqual(['checking'])
    const stored = Array.from({ length: localStorage.length }, (_, i) =>
      localStorage.getItem(localStorage.key(i) ?? ''),
    ).join()
    expect(stored).not.toContain('REWE')
    drafts.discardAll()
    expect(drafts.count).toBe(0)
  })
})
