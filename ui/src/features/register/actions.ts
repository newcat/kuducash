import { useQueryClient } from '@tanstack/vue-query'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import type { RegisterEntryDto } from '@/api/generated/types'
import { useKuduCashMutation } from '@/api/queries'
import { showUndoToast } from '@/commands/undo'

/**
 * The register's row changes (FEAT-REGISTER 10.6, 10.7, 10.9), each one application command
 * with one history entry. Each refreshes every query, since balances change everywhere.
 */
export function useTransactionActions() {
  const client = useClient()
  const queryClient = useQueryClient()
  const { t } = useI18n()
  const refresh = () => queryClient.invalidateQueries()
  const mutation = <V, R>(fn: (v: V) => Promise<R>) => useKuduCashMutation<R, V>({ mutationFn: fn })

  const removeM = mutation((id: string) => client.call('delete_transaction', { id }))
  const voidM = mutation((v: { id: string; reason: string }) => client.call('void_transaction', v))
  const unvoidM = mutation((id: string) => client.call('unvoid_transaction', { id }))
  const clearedM = mutation((v: { account: string; transactions: string[]; cleared: boolean }) =>
    client.call('set_cleared', v),
  )

  return {
    /** Deletes at once, with Undo in the toast (UX-PRINCIPLES P5). */
    async remove(e: RegisterEntryDto): Promise<void> {
      await removeM.mutateAsync(e.transaction.id)
      await refresh()
      showUndoToast(t('register.toast.deleted', { description: e.transaction.description }))
    },
    async void(e: RegisterEntryDto, reason: string): Promise<void> {
      await voidM.mutateAsync({ id: e.transaction.id, reason })
      await refresh()
      showUndoToast(t('register.toast.voided', { description: e.transaction.description }))
    },
    /** Runs at once and stays quiet (UX-PRINCIPLES P3). */
    async unvoid(e: RegisterEntryDto): Promise<void> {
      await unvoidM.mutateAsync(e.transaction.id)
      await refresh()
    },
    /** No toast: the row's icon is the feedback. */
    async setCleared(account: string, e: RegisterEntryDto, cleared: boolean): Promise<void> {
      await clearedM.mutateAsync({ account, transactions: [e.transaction.id], cleared })
      await refresh()
    },
  }
}
