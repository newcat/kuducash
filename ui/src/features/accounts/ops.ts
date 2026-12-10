import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useQueryClient } from '@tanstack/vue-query'
import { useRouter } from 'vue-router'
import { useClient } from '@/api'
import type { AccountDto } from '@/api/generated/types'
import { localToday, useAllAccounts, useAllCommodities } from '@/api/queries'
import { useFormat } from '@/i18n/context'
import { commodityView } from '@/i18n/format/commodity'
import { formatMoney } from '@/i18n/format/money'
import { canReconcile } from '@/features/reconcile/present'
import { startStatementImport } from '@/features/import-bank/commands'
import { useTargetAccountDialog } from '@/features/import-bank/dialog'
import { statementEligible } from '@/features/import-bank/eligible'
import { useReconcileDialog } from '@/features/reconcile/dialog'
import { useFailureReport } from '@/shell/session'
import { usePrefsStore } from '@/stores/prefs'
import { usePriceDialog } from '@/features/prices/dialog'
import { presentValue } from '@/shell/sidebar-values'
import type { SidebarBalancesDto } from '@/api/generated/types'
import { useAccountActions } from './actions'
import type { AccountOps } from './commands'
import { useAccountDialogs } from './dialogs'

/** The account operations that commands, the tree and its menu share (FEAT-ACCOUNTS 5–8). */
export function useAccountOps(): AccountOps & { actions: ReturnType<typeof useAccountActions> } {
  const client = useClient()
  const dialogs = useAccountDialogs()
  const actions = useAccountActions()
  const prefs = usePrefsStore()
  const router = useRouter()
  const report = useFailureReport()
  const { t } = useI18n()
  const format = useFormat()
  const accounts = useAllAccounts()
  const commodities = useAllCommodities()
  const byId = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
  const account = (id: string): AccountDto | null => byId.value.get(id) ?? null
  const usage = (id: string) =>
    client.call('account_usage', { id, today: localToday() }, { background: true })

  /** §6.2: "It still holds €120.00, which keeps counting in your totals." */
  const holdsHint = async (id: string): Promise<string | undefined> => {
    const { balances } = await usage(id)
    const views = new Map((commodities.data.value ?? []).map((c) => [c.id, commodityView(c)]))
    const amounts = balances.flatMap((m) => {
      const c = views.get(m.commodity)
      return c ? [formatMoney(m.amount, c, format.value)] : []
    })
    return amounts.length > 0
      ? t('accounts.toast.still_holds', { amount: amounts.join(', ') })
      : undefined
  }

  const queryClient = useQueryClient()
  const priceDialog = usePriceDialog()
  /** The marker the sidebar shows for the account, from the sidebar balances already loaded. */
  const needsPrice = (a: AccountDto): boolean =>
    queryClient.getQueriesData<SidebarBalancesDto>({ queryKey: ['sidebar'] }).some(([, data]) =>
      (data?.rows ?? []).some((r) => {
        if (r.account !== a.id) return false
        const marker = presentValue(r.value)?.marker
        return marker === 'missing' || marker === 'stale'
      }),
    )

  const reconcileDialog = useReconcileDialog()
  const targetDialog = useTargetAccountDialog()
  const statementEligibleHere = (a: AccountDto) =>
    statementEligible(a, commodities.data.value ?? [])

  return {
    actions,
    open: (id) => void router.push(`/accounts/${id}`),
    reconcile: (id) => {
      reconcileDialog.open(id)
    },
    statementEligible: statementEligibleHere,
    needsPrice,
    addPrice: (a) => {
      priceDialog.openAdd({ commodity: a.commodity })
    },
    importStatement: (id) => {
      void startStatementImport({
        router,
        accountId: id,
        ask: (source) => {
          targetDialog.ask(source)
        },
      }).catch(report)
    },
    reconcilable: (a) =>
      canReconcile(
        a,
        (commodities.data.value ?? []).find((c) => c.id === a.commodity),
      ),
    add: (o) => {
      dialogs.openAdd(o)
    },
    edit: (id) => {
      dialogs.openEdit(id)
    },
    rename: (id) => {
      dialogs.startRename(id)
    },
    move: (id) => {
      dialogs.openMove(id)
    },
    merge: (id) => {
      dialogs.openDelete(id, { merge: true })
    },
    setHidden: (id, hidden) => {
      void (async () => {
        try {
          const hint = hidden ? await holdsHint(id) : undefined
          await actions.setHidden(id, hidden, hint)
        } catch (e) {
          report(e)
        }
      })()
    },
    // §7.1: an account without transactions and sub-accounts goes at once; any other asks.
    remove: (id) => {
      void (async () => {
        try {
          const a = account(id)
          if (!a) return
          const u = await usage(id)
          if (u.transactions === 0 && u.children === 0) await actions.remove(a)
          else dialogs.openDelete(id)
        } catch (e) {
          report(e)
        }
      })()
    },
    toggleShowHidden: () => {
      prefs.set('showHidden', !prefs.prefs.showHidden)
    },
    startingBalances: () => void router.push('/settings/book#starting-balances'),
    history: (id) => void router.push(`/history/accounts/${id}`),
  }
}
