import { useQueryClient } from '@tanstack/vue-query'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { useClient } from '@/api'
import type {
  AccountDraftDto,
  AccountDto,
  ParentChoiceDto,
  StartingBalanceDto,
} from '@/api/generated/types'
import { useKuduCashMutation } from '@/api/queries'
import { useUndoRedo } from '@/commands/undo'
import { useToast } from '@/design-system/components/toast'

/**
 * The account changes of FEAT-ACCOUNTS, each one application command (DOM-HISTORY). Each
 * refreshes the queries that show accounts and offers Undo where the spec asks for it.
 */
export function useAccountActions() {
  const client = useClient()
  const queryClient = useQueryClient()
  const router = useRouter()
  const route = useRoute()
  const toast = useToast()
  const undo = useUndoRedo()
  const { t } = useI18n()

  // Every view may show accounts, balances or the undo peek.
  const refresh = () => queryClient.invalidateQueries()
  const withUndo = (text: string) => {
    toast.show({ text, action: { label: t('command.history.undo'), run: () => void undo.undo() } })
  }
  // Plan decision 12: leaving a deleted account's view for the merge target or Overview.
  const leave = async (id: string, to: string | null) => {
    if (route.params.accountId === id) await router.push(to ? `/accounts/${to}` : '/overview')
  }
  const mutation = <V, R>(fn: (v: V) => Promise<R>) => useKuduCashMutation<R, V>({ mutationFn: fn })

  const createM = mutation((v: { draft: AccountDraftDto; starting: StartingBalanceDto | null }) =>
    client.call('create_account', { draft: v.draft, starting_balance: v.starting }),
  )
  const updateM = mutation((account: AccountDto) => client.call('update_account', { account }))
  const renameM = mutation((v: { id: string; name: string }) => client.call('rename_account', v))
  const moveM = mutation((v: { id: string; parent: string | null }) =>
    client.call('move_account', v),
  )
  const hiddenM = mutation((v: { id: string; hidden: boolean }) =>
    client.call('set_account_hidden', v),
  )
  const removeM = mutation((id: string) => client.call('delete_account', { id }))
  const deleteMovingM = mutation(
    (v: { id: string; transactions_to: string | null; children_to: ParentChoiceDto | null }) =>
      client.call('delete_account_moving', v),
  )

  return {
    /**
     * Creates the account (and its starting balance) and opens its view (plan decision 12),
     * unless it was created for an entry, which it returns to (FEAT-ACCOUNTS 2.4).
     */
    async create(
      draft: AccountDraftDto,
      starting: StartingBalanceDto | null,
      opts: { open?: boolean } = {},
    ): Promise<AccountDto> {
      const done = await createM.mutateAsync({ draft, starting })
      await refresh()
      if (opts.open ?? true) await router.push(`/accounts/${done.value.id}`)
      return done.value
    },
    /** Edits apply without leaving the current view (§2.4). */
    async update(account: AccountDto): Promise<AccountDto> {
      const done = await updateM.mutateAsync(account)
      await refresh()
      return done.value
    },
    async rename(id: string, name: string): Promise<AccountDto> {
      const done = await renameM.mutateAsync({ id, name })
      await refresh()
      return done.value
    },
    /** §5.4: "Moved 'Coffee' into Food", with Undo. */
    async move(id: string, parent: { id: string; name: string } | null): Promise<AccountDto> {
      const done = await moveM.mutateAsync({ id, parent: parent?.id ?? null })
      await refresh()
      withUndo(
        parent
          ? t('accounts.toast.moved', { name: done.value.name, parent: parent.name })
          : t('accounts.toast.moved_top', { name: done.value.name }),
      )
      return done.value
    },
    /** §6.1: "Hid 'Old savings'", with Undo, and the balance hint of §6.2 when given. */
    async setHidden(id: string, hidden: boolean, hint?: string): Promise<AccountDto> {
      const done = await hiddenM.mutateAsync({ id, hidden })
      await refresh()
      const name = done.value.name
      const text = hidden ? t('accounts.toast.hid', { name }) : t('accounts.toast.unhid', { name })
      withUndo(hint ? t('accounts.toast.with_hint', { text, hint }) : text)
      return done.value
    },
    /** §7.1: "Deleted 'Coffee'", with Undo. */
    async remove(account: AccountDto): Promise<void> {
      await removeM.mutateAsync(account.id)
      await leave(account.id, null)
      await refresh()
      withUndo(t('accounts.toast.deleted', { name: account.name }))
    },
    /** §7.2: one command that moves transactions and sub-accounts, then deletes. */
    async deleteMoving(
      account: AccountDto,
      transactionsTo: string | null,
      childrenTo: ParentChoiceDto | null,
    ): Promise<void> {
      await deleteMovingM.mutateAsync({
        id: account.id,
        transactions_to: transactionsTo,
        children_to: childrenTo,
      })
      await leave(account.id, transactionsTo)
      await refresh()
      withUndo(t('accounts.toast.deleted', { name: account.name }))
    },
  }
}

export type AccountActions = ReturnType<typeof useAccountActions>
