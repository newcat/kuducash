<script setup lang="ts">
import { computed, onBeforeUnmount, watchEffect } from 'vue'
import { useI18n } from 'vue-i18n'
import type { OverviewPeriodDto } from '@/api/generated/types'
import { localToday, useAllAccounts } from '@/api/queries'
import { useCommandRegistry } from '@/commands/registry'
import OButton from '@/design-system/components/OButton.vue'
import OEmptyState from '@/design-system/components/OEmptyState.vue'
import OPending from '@/design-system/components/OPending.vue'
import { useDelayedFlag } from '@/design-system/components/pending'
import ViewHeader from '@/shell/ViewHeader.vue'
import { usePrefsStore } from '@/stores/prefs'
import { useRegisterSession } from '@/stores/register-session'
import { useIsFetching } from '@tanstack/vue-query'
import { overviewFallback } from './add-transaction'
import NeedsAttention from './NeedsAttention.vue'
import NetWorthTile from './NetWorthTile.vue'
import { useRecentTransactions } from './queries'
import RecentlyAdded from './RecentlyAdded.vue'
import IncomeSpendingTile from './IncomeSpendingTile.vue'
import TopSpendingTile from './TopSpendingTile.vue'

/**
 * Overview (FEAT-OVERVIEW): three key figures, what needs attention and the last transactions
 * entered. A book without transactions shows one empty state instead of figures and the table.
 */
const { t } = useI18n()
const registry = useCommandRegistry()
const prefs = usePrefsStore()
const session = useRegisterSession()
const accounts = useAllAccounts()
// One day for the whole mount, so every query of the view asks about the same today.
const today = localToday()
const recent = useRecentTransactions(today)
// The key figures cover the Category totals period; None keeps the month (FEAT-OVERVIEW 1.6).
const period = computed<OverviewPeriodDto>(() =>
  prefs.prefs.categoryTotals === 'this_year' ? 'this_year' : 'this_month',
)

const addTransaction = computed(() => registry.byId('transaction.new'))
const importStatement = computed(() => registry.byId('account.importStatement'))
const canAdd = computed(() => addTransaction.value?.available() ?? false)
const addLabel = computed(() => t(addTransaction.value?.label ?? 'command.transaction.new'))

// Add transaction (and N) opens the first Asset account's register, or offers an account when
// there is none (decision 4); only while Overview is shown.
watchEffect(() => {
  if (accounts.data.value === undefined) return
  session.setOverviewFallback(overviewFallback(accounts.data.value, prefs.language))
})
onBeforeUnmount(() => {
  session.setOverviewFallback(null)
})

const emptyBook = computed(() => recent.data.value?.length === 0)
const fetching = useIsFetching({ queryKey: ['overview', 'figure'] })
const showPending = useDelayedFlag(computed(() => fetching.value > 0))
</script>

<template>
  <ViewHeader :title="t('overview.title')">
    <template #primary>
      <OButton variant="primary" :disabled="!canAdd" @click="void addTransaction?.run()">{{
        addLabel
      }}</OButton>
    </template>
  </ViewHeader>
  <div class="overview">
    <OPending v-if="showPending" />
    <OEmptyState v-if="emptyBook" :title="t('overview.empty_hint')" text="">
      <template #actions>
        <OButton variant="primary" :disabled="!canAdd" @click="void addTransaction?.run()">{{
          addLabel
        }}</OButton>
        <OButton
          v-if="importStatement?.available() ?? false"
          @click="void importStatement?.run()"
          >{{ t('command.account.import_statement') }}</OButton
        >
      </template>
    </OEmptyState>
    <template v-else>
      <div class="overview__tiles">
        <NetWorthTile :today="today" :period="period" />
        <IncomeSpendingTile :today="today" :period="period" />
        <TopSpendingTile :today="today" :period="period" />
      </div>
    </template>
    <!-- Also in an empty book: a pending statement or price may still need attention (5.1). -->
    <NeedsAttention :today="today" />
    <RecentlyAdded v-if="!emptyBook" :today="today" />
  </div>
</template>

<style scoped>
.overview {
  container-type: inline-size;
  display: flex;
  flex-direction: column;
  gap: var(--o-space-6);
  padding: var(--o-space-4);
}
/* Three tiles in a row; they stack when the view is narrow. */
.overview__tiles {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: var(--o-space-4);
}
@container (max-inline-size: 48rem) {
  .overview__tiles {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
