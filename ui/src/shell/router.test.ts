import { cleanup, screen } from '@testing-library/vue'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { mountShell, settle, stubLayout } from '@/test/shell'

describe('router', () => {
  let restoreLayout: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restoreLayout = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restoreLayout()
  })

  it('UX-APP-SHELL-AC6: back restores scroll position and focus', async () => {
    const { router } = await mountShell({ path: '/overview' })
    const main = document.getElementById('main') as HTMLElement
    const search = screen.getByRole('button', { name: /Search or run a command/ })
    main.scrollTop = 300
    search.focus()

    await router.push('/accounts/checking')
    await settle()
    expect(main.scrollTop).toBe(0)
    expect(document.activeElement?.textContent).toBe('Checking')
    await router.push('/accounts/checking/transactions/t1')
    await settle()

    router.back()
    await settle()
    expect(router.currentRoute.value.path).toBe('/accounts/checking')
    router.back()
    await settle()
    expect(router.currentRoute.value.path).toBe('/overview')
    expect(main.scrollTop).toBe(300)
    expect(document.activeElement).toBe(search)

    router.forward()
    await settle()
    expect(router.currentRoute.value.path).toBe('/accounts/checking')
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Checking')
  })

  it('unknown paths render the not-found view; /_design does not exist without the gallery flag', async () => {
    const { router } = await mountShell({ path: '/_design' })
    expect(router.currentRoute.value.matched[0]?.path).toBe('/:pathMatch(.*)*')
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Not found')
  })

  it("FEAT-HISTORY-AC21: an unknown history path shows not found, and /history/entries/abc doesn't match", async () => {
    const { router } = await mountShell({ path: '/history/entries/abc' })
    expect(router.currentRoute.value.matched[0]?.path).toBe('/:pathMatch(.*)*')
    await router.push('/history/budgets/x')
    await settle()
    expect(router.currentRoute.value.matched[0]?.path).toBe('/:pathMatch(.*)*')
    for (const path of [
      '/history',
      '/history/entries/12',
      '/history/transactions/t1',
      '/history/accounts/a1',
      '/history/prices/p1',
    ]) {
      expect(router.resolve(path).matched[0]?.path).not.toBe('/:pathMatch(.*)*')
    }
  })

  it('/accounts/checking/reconcile resolves to the reconcile view', async () => {
    const { router } = await mountShell({ path: '/' })
    const r = router.resolve('/accounts/checking/reconcile')
    expect(r.meta.view).toBe('reconcile')
    expect(r.meta.titleKey).toBe('reconcile.title')
  })

  it('FEAT-PRICES: /prices and /prices/<id> resolve, and carry only ids', async () => {
    const { router } = await mountShell({ path: '/overview' })
    const update = router.resolve('/prices?focus=vwce')
    expect(update.matched).toHaveLength(1)
    expect(update.meta).toMatchObject({ state: 'open', titleKey: 'prices.title', view: 'prices' })
    const list = router.resolve('/prices/vwce')
    expect(list.params).toEqual({ commodityId: 'vwce' })
    expect(list.meta).toMatchObject({ state: 'open', view: 'price-list' })
  })
})
