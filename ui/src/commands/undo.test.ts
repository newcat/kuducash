import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'
import { cleanup, render, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { flushPromises } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { useI18n } from 'vue-i18n'
import { clientKey } from '@/api'
import type { PreviewDto } from '@/api/generated/types'
import { createMockClient, type MockHandlers } from '@/api/mock'
import KToastHost from '@/design-system/components/KToastHost.vue'
import { resetToasts } from '@/design-system/components/toast'
import { createKuduCashI18n } from '@/i18n'
import { installUndo, showUndoToast, useUndoRedo, type UndoRedo } from './undo'

const REWE: PreviewDto = {
  seq: 7,
  command: 'delete_transaction',
  summary: { key: 'history.delete_transaction', params: { description: 'REWE Markt' } },
}

async function setup(handlers: MockHandlers) {
  const client = createMockClient(handlers)
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const invalidate = vi.spyOn(queryClient, 'invalidateQueries')
  const holder: { api?: UndoRedo } = {}
  const Host = defineComponent({
    setup() {
      const api = useUndoRedo()
      holder.api = api
      const { t } = useI18n()
      installUndo({ undo: () => api.undo(), t: (k) => t(k) })
      return () => h(KToastHost)
    },
  })
  render(Host, {
    global: {
      plugins: [createPinia(), createKuduCashI18n('en'), [VueQueryPlugin, { queryClient }]],
      provide: { [clientKey as symbol]: client },
    },
  })
  await flushPromises()
  if (!holder.api) throw new Error('not mounted')
  return { api: holder.api, client, invalidate }
}

describe('undo and redo', () => {
  afterEach(() => {
    cleanup()
    resetToasts()
    installUndo(null)
  })

  it('UX-APP-SHELL-AC11: undo label reads "Undo: Deleted transaction \'REWE Markt\'"', async () => {
    const { api } = await setup({ peek_undo: () => REWE, peek_redo: () => null })
    expect(api.undoLabel.value).toBe("Undo: Deleted transaction 'REWE Markt'")
    expect(api.canUndo.value).toBe(true)
    expect(api.redoLabel.value).toBe('Redo')
  })

  it('UX-APP-SHELL-AC11: with nothing to undo the command is unavailable', async () => {
    const { api } = await setup({ peek_undo: () => null, peek_redo: () => null })
    expect(api.canUndo.value).toBe(false)
    expect(api.undoLabel.value).toBe('Undo')
  })

  it('UX-PRINCIPLES-AC3 (infrastructure): the Undo toast action calls the undo operation', async () => {
    const undo = vi.fn(() => ({ value: REWE.summary, seq: 8 }))
    const { client, invalidate } = await setup({
      peek_undo: () => REWE,
      peek_redo: () => null,
      undo,
    })
    showUndoToast("Deleted transaction 'REWE Markt'")
    await flushPromises()
    await userEvent.click(screen.getByRole('button', { name: 'Undo' }))
    await flushPromises()
    expect(undo).toHaveBeenCalledOnce()
    expect(client.calls.filter((c) => c.name === 'undo')).toHaveLength(1)
    expect(invalidate).toHaveBeenCalled()
  })
})
