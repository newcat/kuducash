<script setup lang="ts">
import { CalendarClock, Clock, ListChecks } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DateText, SearchResultRowDto } from '@/api/generated/types'
import { useAllAccounts, useAllCommodities } from '@/api/queries'
import KBadge from '@/design-system/components/KBadge.vue'
import KButton from '@/design-system/components/KButton.vue'
import KIcon from '@/design-system/components/KIcon.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KLink from '@/design-system/components/KLink.vue'
import KDate from '@/design-system/components/KDate.vue'
import ResultText from '@/features/search/ResultText.vue'
import { fullName } from '@/features/register/present'
import { useSearchSession } from '@/features/search/session'
import { useFormat } from '@/i18n/context'
import { commodityView } from '@/i18n/format/commodity'
import { formatDate } from '@/i18n/format/date'
import { formatMoney } from '@/i18n/format/money'
import { usePrefsStore } from '@/stores/prefs'
import { sidebarOrder } from './add-transaction'
import { comingUpUrl, missingPricesText, stalePricesText } from './present'
import { useOverviewAttention } from './queries'

/**
 * Needs attention (FEAT-OVERVIEW 3): missing and out-of-date prices, reconciliations in progress
 * and the coming week. Renders nothing when there is nothing to do (AC8).
 */
const props = defineProps<{ today: DateText }>()
const { t, locale } = useI18n()
const ctx = useFormat()
const session = useSearchSession()
const prefs = usePrefsStore()
const attention = useOverviewAttention(props.today)
const accounts = useAllAccounts()
const commodities = useAllCommodities()

const failed = computed(
  () =>
    (attention.isError.value && attention.data.value === undefined) ||
    (accounts.isError.value && accounts.data.value === undefined) ||
    (commodities.isError.value && commodities.data.value === undefined),
)
const accountsById = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
const commoditiesById = computed(
  () => new Map((commodities.data.value ?? []).map((c) => [c.id, c])),
)
const symbol = (id: string) => commoditiesById.value.get(id)?.symbol ?? id

const data = computed(() =>
  accounts.data.value && commodities.data.value ? (attention.data.value ?? null) : null,
)
const empty = computed(() => {
  const d = data.value
  return (
    d === null ||
    (d.missing_prices.length === 0 &&
      d.stale_prices.length === 0 &&
      d.reconciliations.length === 0 &&
      d.coming_up_total === 0)
  )
})

const missing = computed(() =>
  missingPricesText((data.value?.missing_prices ?? []).map(symbol), t, locale.value),
)
const stale = computed(() =>
  stalePricesText(
    (data.value?.stale_prices ?? []).map((s) => ({
      symbol: symbol(s.commodity),
      days: s.age_days,
    })),
    t,
  ),
)
const reconciliations = computed(() => {
  // The core orders by name; the sidebar puts accounts with a number first (resolved question 8).
  const order = sidebarOrder(accounts.data.value ?? [], prefs.language)
  const position = (id: string) => order.get(id) ?? Number.MAX_SAFE_INTEGER
  const items = [...(data.value?.reconciliations ?? [])].sort(
    (x, y) => position(x.account) - position(y.account),
  )
  return items.map((r) => {
    const account = accountsById.value.get(r.account)
    return {
      id: r.account,
      text: t('overview.attention.reconciling', {
        account: account ? fullName(account, accountsById.value) : r.account,
        date: formatDate(r.statement_date, ctx.value, 'medium'),
      }),
    }
  })
})

function amount(r: SearchResultRowDto): string {
  const c = commoditiesById.value.get(r.amount.commodity)
  return c ? formatMoney(r.amount.amount, commodityView(c), ctx.value) : r.amount.amount
}

function retry(): void {
  void attention.refetch()
  void accounts.refetch()
  void commodities.refetch()
}

function showAll(): void {
  void session.open('', comingUpUrl(props.today))
}
</script>

<template>
  <section v-if="failed || !empty" aria-labelledby="needs-attention-title" class="attention">
    <h2 id="needs-attention-title" class="attention__title">
      {{ t('overview.attention.title') }}
    </h2>
    <KInlineMessage v-if="failed" tone="info">
      {{ t('overview.attention.error') }}
      <template #action>
        <KButton @click="retry">{{ t('shell.fatal.retry') }}</KButton>
      </template>
    </KInlineMessage>
    <ul v-else-if="data" class="attention__list">
      <li v-if="data.missing_prices.length > 0" data-attention="missing">
        <KInlineMessage tone="warning">
          {{ missing }}
          <template #action>
            <KLink :to="{ path: '/prices', query: { focus: data.missing_prices[0] } }">{{
              t('overview.attention.add_price')
            }}</KLink>
          </template>
        </KInlineMessage>
      </li>
      <li v-if="data.stale_prices.length > 0" class="attention__item" data-attention="stale">
        <KIcon :icon="Clock" class="attention__icon" />
        <p class="attention__text">{{ stale }}</p>
        <KLink to="/prices">{{ t('overview.attention.update_prices') }}</KLink>
      </li>
      <li
        v-for="r in reconciliations"
        :key="r.id"
        class="attention__item"
        data-attention="reconciliation"
      >
        <KIcon :icon="ListChecks" class="attention__icon" />
        <p class="attention__text">{{ r.text }}</p>
        <KLink :to="`/accounts/${r.id}/reconcile`">{{ t('overview.attention.continue') }}</KLink>
      </li>
      <li v-if="data.coming_up_total > 0" class="attention__item" data-attention="coming_up">
        <KIcon :icon="CalendarClock" class="attention__icon" />
        <div class="attention__text">
          <p class="attention__heading">
            {{
              t(
                'overview.attention.coming_up',
                { count: String(data.coming_up_total) },
                data.coming_up_total,
              )
            }}
          </p>
          <ul class="attention__lines">
            <li
              v-for="r in data.coming_up"
              :key="r.transaction"
              class="attention__line"
              data-testid="coming-up-line"
            >
              <KDate :value="r.post_date" />
              <ResultText :segments="r.description" />
              <KBadge v-if="r.voided">{{ t('register.voided') }}</KBadge>
              <span class="attention__amount">{{ amount(r) }}</span>
            </li>
          </ul>
        </div>
        <KButton variant="ghost" @click="showAll">{{ t('overview.attention.show_all') }}</KButton>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.attention {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
}
.attention__title {
  margin: 0;
  font-size: var(--k-text-sm);
  font-weight: var(--k-weight-medium);
  color: var(--k-color-text-muted);
}
.attention__list,
.attention__lines {
  list-style: none;
  margin: 0;
  padding: 0;
}
.attention__list {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
}
.attention__item {
  display: flex;
  align-items: flex-start;
  gap: var(--k-space-3);
  padding: var(--k-space-3) var(--k-space-4);
  background: var(--k-color-surface);
  border: 1px solid var(--k-color-border-subtle);
  border-radius: var(--k-radius-md);
}
.attention__icon {
  color: var(--k-color-text-muted);
  margin-block-start: var(--k-space-1);
}
.attention__text {
  flex: 1;
  margin: 0;
  min-inline-size: 0;
}
.attention__heading {
  margin: 0;
}
.attention__lines {
  color: var(--k-color-text-muted);
}
.attention__line {
  display: flex;
  gap: var(--k-space-3);
  align-items: baseline;
}
.attention__amount {
  margin-inline-start: auto;
  font-variant-numeric: var(--k-font-numeric);
}
</style>
