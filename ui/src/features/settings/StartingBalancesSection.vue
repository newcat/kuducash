<script setup lang="ts">
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, h, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import type { AccountDto, StartingBalanceRowDto } from '@/api/generated/types'
import { useAllAccounts, useAllCommodities, useOcashMutation } from '@/api/queries'
import { useUndoRedo } from '@/commands/undo'
import OButton from '@/design-system/components/OButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OSkeleton from '@/design-system/components/OSkeleton.vue'
import OTable from '@/design-system/components/OTable.vue'
import type { OColumn } from '@/design-system/components/table'
import { useToast } from '@/design-system/components/toast'
import { typeOf } from '@/features/accounts/account-types'
import { useFormat } from '@/i18n/context'
import { commodityView } from '@/i18n/format/commodity'
import { formatDate } from '@/i18n/format/date'
import { formatMoney } from '@/i18n/format/money'
import { buildTree, flattenVisible } from '@/shell/tree'
import { useFailureReport } from '@/shell/session'
import { usePrefsStore } from '@/stores/prefs'
import StartingBalanceDialog from './StartingBalanceDialog.vue'

/** Settings → Book → Starting balances (FEAT-ACCOUNTS 4.4, plan decision 11). */
const i18n = useI18n()
const { t } = i18n
const client = useClient()
const queryClient = useQueryClient()
const toast = useToast()
const undo = useUndoRedo()
const report = useFailureReport()
const format = useFormat()
const prefs = usePrefsStore()
const accounts = useAllAccounts()
const commodities = useAllCommodities()
const byId = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
const commodityById = computed(() => new Map((commodities.data.value ?? []).map((c) => [c.id, c])))

const list = useQuery({
  queryKey: ['starting_balances'] as const,
  queryFn: () => client.call('starting_balances', {}),
})
const rows = computed(() => list.data.value ?? [])

/** "€312.40 Charge": the amount without its sign, and the direction label of the type. */
function amountText(r: StartingBalanceRowDto): string {
  const a = byId.value.get(r.account)
  const c = a ? commodityById.value.get(a.commodity) : undefined
  if (!a || !c) return r.amount
  const negative = r.amount.startsWith('-')
  const set = typeOf(a.class, a.kind)?.directions ?? 'asset'
  return t('settings.starting_balances.amount', {
    amount: formatMoney(r.amount.replace(/^-/, ''), commodityView(c), format.value),
    direction: t(`direction.${set}.${negative ? 'minus' : 'plus'}`),
  })
}

const editing = ref<StartingBalanceRowDto | null>(null)
const adding = ref(false)
const withUndo = (text: string) => {
  toast.show({ text, action: { label: t('command.history.undo'), run: () => void undo.undo() } })
}
const setM = useOcashMutation({
  mutationFn: (v: { account: string; transaction: string | null; amount: string; as_of: string }) =>
    client.call('set_starting_balance', {
      ...v,
      labels: {
        account_name: t('setup.accounts.starting_balances'),
        description: t('setup.accounts.starting_balance'),
      },
    }),
})
const removeM = useOcashMutation({
  mutationFn: (id: string) => client.call('delete_transaction', { id }),
})

async function save(
  row: StartingBalanceRowDto | null,
  account: AccountDto,
  amount: string,
  asOf: string,
): Promise<void> {
  await setM.mutateAsync({
    account: account.id,
    transaction: row?.transaction ?? null,
    amount,
    as_of: asOf,
  })
  await queryClient.invalidateQueries()
  withUndo(
    row
      ? t('settings.starting_balances.changed', { name: account.name })
      : t('settings.starting_balances.added', { name: account.name }),
  )
}
async function remove(r: StartingBalanceRowDto): Promise<void> {
  try {
    await removeM.mutateAsync(r.transaction)
    await queryClient.invalidateQueries()
    withUndo(
      t('settings.starting_balances.removed', { name: byId.value.get(r.account)?.name ?? '' }),
    )
  } catch (e) {
    report(e)
  }
}

/** Accounts that may get a starting balance: Asset or Liability in a currency, without one. */
const candidates = computed(() => {
  const taken = new Set(rows.value.map((r) => r.account))
  const tree = buildTree(accounts.data.value ?? [], {
    expert: true,
    showHidden: false,
    language: prefs.language,
  })
  return flattenVisible(tree, new Set(tree.byId.keys())).flatMap((n) => {
    const a = byId.value.get(n.id)
    const ok =
      a &&
      (a.class === 'asset' || a.class === 'liability') &&
      !a.placeholder &&
      !taken.has(a.id) &&
      commodityById.value.get(a.commodity)?.is_currency === true
    return ok ? [a] : []
  })
})

const columns = computed<OColumn<StartingBalanceRowDto>[]>(() => [
  {
    id: 'account',
    header: t('settings.starting_balances.account'),
    cell: (r) => byId.value.get(r.account)?.name ?? '',
  },
  {
    id: 'amount',
    header: t('settings.starting_balances.amount_header'),
    cell: amountText,
    numeric: true,
  },
  {
    id: 'date',
    header: t('settings.starting_balances.date'),
    cell: (r) => formatDate(r.date, format.value, 'medium'),
  },
  {
    id: 'actions',
    header: t('settings.starting_balances.actions'),
    cell: (r) =>
      h('span', { class: 'starting__actions' }, [
        h(OButton, { variant: 'ghost', onClick: () => (editing.value = r) }, () =>
          t('settings.starting_balances.edit'),
        ),
        h(OButton, { variant: 'ghost', onClick: () => void remove(r) }, () =>
          t('settings.starting_balances.remove'),
        ),
      ]),
  },
])
</script>

<template>
  <section class="starting" aria-labelledby="starting-balances">
    <h2 id="starting-balances" class="starting__title" tabindex="-1">
      {{ t('settings.starting_balances.title') }}
    </h2>
    <OSkeleton v-if="list.isPending.value" :rows="3" />
    <OInlineMessage v-else-if="list.isError.value && !list.data.value" tone="danger">
      {{ t('settings.starting_balances.error') }}
      <template #action>
        <OButton @click="list.refetch()">{{ t('shell.fatal.retry') }}</OButton>
      </template>
    </OInlineMessage>
    <p v-else-if="rows.length === 0" class="starting__empty">
      {{ t('settings.starting_balances.empty') }}
    </p>
    <OTable
      v-else
      class="starting__table"
      :rows="rows"
      :columns="columns"
      :row-key="(r: StartingBalanceRowDto) => r.transaction"
      :label="t('settings.starting_balances.title')"
    />
    <div>
      <OButton @click="adding = true">{{ t('settings.starting_balances.add') }}</OButton>
    </div>
    <StartingBalanceDialog
      v-if="editing"
      :row="editing"
      :accounts="[byId.get(editing.account)].filter((a): a is AccountDto => a !== undefined)"
      :commodities="commodityById"
      :save="(a, amount, asOf) => save(editing, a, amount, asOf)"
      @close="editing = null"
    />
    <StartingBalanceDialog
      v-if="adding"
      :row="null"
      :accounts="candidates"
      :commodities="commodityById"
      :save="(a, amount, asOf) => save(null, a, amount, asOf)"
      @close="adding = false"
    />
  </section>
</template>

<style scoped>
.starting {
  display: flex;
  flex-direction: column;
  gap: var(--o-gap-stack);
}
.starting__title {
  margin: 0;
  font-size: var(--o-text-lg);
}
.starting__title:focus-visible {
  outline: var(--o-focus-ring);
  outline-offset: var(--o-focus-ring-offset);
}
.starting__empty {
  margin: 0;
  color: var(--o-color-text-muted);
}
.starting__table {
  max-block-size: calc(var(--o-row-height) * 12);
}
:deep(.starting__actions) {
  display: inline-flex;
  gap: var(--o-space-2);
}
</style>
