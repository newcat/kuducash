import { cleanup } from '@testing-library/vue'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { useCommandRegistry } from '@/commands/registry'
import { resetToasts } from '@/design-system/components/toast'
import { mountShell, settle, stubLayout } from '@/test/shell'
import { AC3_ROWS, reconcileBook } from './testing'

const RECONCILE = [
  'reconcile.toggle',
  'reconcile.tickAll',
  'reconcile.untickAll',
  'reconcile.editStatement',
  'reconcile.adjust',
  'reconcile.finish',
  'reconcile.later',
  'reconcile.stop',
]

describe('reconcile commands', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    resetToasts()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it("the palette lists the reconcile commands only in the reconcile view, and reconcile.adjust only while the difference isn't zero", async () => {
    const book = reconcileBook()
    const { router } = await mountShell({
      path: '/accounts/checking/reconcile',
      handlers: book.handlers,
    })
    await settle()
    const registry = useCommandRegistry()
    const ids = (view: string) => registry.inContext(view).map((c) => c.id)
    expect(RECONCILE.every((id) => ids('reconcile').includes(id))).toBe(true)
    expect(RECONCILE.some((id) => ids('register').includes(id))).toBe(false)
    expect(registry.byId('reconcile.adjust')?.available()).toBe(true)
    expect(registry.byId('reconcile.finish')?.available()).toBe(false)

    await registry.byId('reconcile.tickAll')?.run()
    await settle()
    expect(book.rows.filter((r) => r.date <= '2026-11-30').every((r) => r.ticked)).toBe(true)
    expect(registry.byId('reconcile.adjust')?.available()).toBe(false)
    expect(registry.byId('reconcile.finish')?.available()).toBe(true)

    await router.push('/accounts/checking')
    await settle()
    expect(RECONCILE.some((id) => registry.byId(id) !== undefined)).toBe(false)
    // The later row wasn't shown, so Tick all left it alone.
    expect(book.rows.find((r) => r.id === AC3_ROWS[3]?.id)?.ticked).toBe(false)
  })
})
