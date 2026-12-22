<script setup lang="ts">
import { Check, LoaderCircle, TriangleAlert } from '@lucide/vue'
import { computed, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import { KuduCashError } from '@/api/errors'
import type { DateText } from '@/api/generated/types'
import { presentError } from '@/api/present'
import KIcon from '@/design-system/components/KIcon.vue'
import KLink from '@/design-system/components/KLink.vue'
import { useFormat } from '@/i18n/context'
import { formatDate } from '@/i18n/format/date'
import { formatDecimal } from '@/i18n/format/number'
import { outcomeMessage, warningMessage, type OutcomeTranslate } from '../price-providers/outcome'
import { opensProvider } from './fetch-present'
import type { RowState } from './fetch-run'

/**
 * One row's cell of the Online column (FEAT-PRICE-PROVIDERS 4.6). Its links stay out of the
 * tab order: the column is for reading, and the row's actions are in its menu and commands.
 */
const props = defineProps<{
  state: RowState | undefined
  symbol: string
  /** The row's currency, as a code. */
  rowCurrency: string
  /** The refreshed row has no usable path from the fetched currency (4.6). */
  noRate: boolean
  /** The editor of the commodity's provider, when it still has one. */
  providerPath: string | null
  /** The commodity's price list, whose Online price section changes the provider. */
  commodityPath: string
}>()
const i18n = useI18n()
const { t } = i18n
const ctx = useFormat()
const describedBy = useId()

const tr: OutcomeTranslate = (key, params) => t(key, params)
const date = (d: DateText) => formatDate(d, ctx.value, 'medium')
const formatPrice = (v: string) => formatDecimal(v, ctx.value.formats, v.split('.')[1]?.length ?? 0)

const kind = computed(() => {
  const s = props.state
  if (!s) return 'none'
  if (s.kind === 'done') {
    switch (s.outcome.kind) {
      case 'fetched':
        return 'fetched'
      case 'no_provider':
        return 'no_provider'
      case 'needs_approval':
        return 'needs_approval'
      default:
        return 'error'
    }
  }
  return s.kind === 'failed' ? 'error' : s.kind
})
/** The message a failure shows in its tooltip and its accessible description. */
const message = computed(() => {
  const s = props.state
  if (s?.kind === 'failed')
    return presentError(
      new KuduCashError(s.code),
      (k, p) => t(k, p ?? {}),
      (k) => i18n.te(k),
    ).message
  if (s?.kind === 'done')
    return outcomeMessage(s.outcome, tr, { symbol: props.symbol, formatDate: date, formatPrice })
      .text
  return ''
})
const fetched = computed(() =>
  props.state?.kind === 'done' && props.state.outcome.kind === 'fetched'
    ? props.state.outcome
    : null,
)
const otherCurrency = computed(() =>
  fetched.value && fetched.value.currency !== props.rowCurrency ? fetched.value : null,
)
const warnings = computed(
  () => fetched.value?.warnings.map((w) => warningMessage(w, tr, date)) ?? [],
)
const link = computed(() => (props.state && opensProvider(props.state)) || false)
</script>

<template>
  <div class="fetch-cell">
    <span v-if="kind === 'queued'" class="fetch-cell__muted">{{ t('prices.fetch.waiting') }}</span>
    <span v-else-if="kind === 'running'" class="fetch-cell__line">
      <KIcon :icon="LoaderCircle" class="fetch-cell__spinner" />
      {{ t('prices.fetch.running') }}
    </span>
    <template v-else-if="kind === 'fetched'">
      <span class="fetch-cell__line">
        <KIcon :icon="Check" />
        {{ t('prices.fetch.fetched') }}
      </span>
      <small v-if="otherCurrency" class="fetch-cell__muted">{{
        t('prices.fetch.saved_as', {
          symbol,
          price: formatPrice(otherCurrency.price),
          currency: otherCurrency.currency,
        })
      }}</small>
      <small v-if="otherCurrency && noRate" class="fetch-cell__muted">{{
        t('prices.fetch.no_rate', { currency: otherCurrency.currency })
      }}</small>
      <small v-for="w in warnings" :key="w" class="fetch-cell__muted">{{ w }}</small>
    </template>
    <template v-else-if="kind === 'no_provider'">
      <span class="fetch-cell__line">
        <KIcon :icon="TriangleAlert" />
        {{ t('prices.fetch.provider_deleted') }}
      </span>
      <KLink :to="commodityPath" tabindex="-1">{{ t('prices.online.title') }}</KLink>
    </template>
    <template v-else-if="kind === 'needs_approval'">
      <span class="fetch-cell__line">
        <KIcon :icon="TriangleAlert" />
        {{ t('prices.fetch.needs_approval') }}
      </span>
      <KLink v-if="providerPath" :to="providerPath" tabindex="-1">{{
        t('prices.fetch.open_provider')
      }}</KLink>
    </template>
    <template v-else-if="kind === 'error'">
      <span class="fetch-cell__line" :title="message" :aria-describedby="describedBy">
        <KIcon :icon="TriangleAlert" />
        {{ t('prices.fetch.couldnt_fetch') }}
      </span>
      <small :id="describedBy" class="fetch-cell__muted fetch-cell__reason" :title="message">{{
        message
      }}</small>
      <KLink v-if="link && providerPath" :to="providerPath" tabindex="-1">{{
        t('prices.fetch.open_provider')
      }}</KLink>
    </template>
    <span v-else-if="kind === 'skipped'" class="fetch-cell__line">
      <KIcon :icon="TriangleAlert" />
      {{ t('prices.fetch.couldnt_save', { symbol }) }}
    </span>
  </div>
</template>

<style scoped>
.fetch-cell {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-1);
  min-inline-size: 0;
}
.fetch-cell__line {
  display: flex;
  align-items: flex-start;
  gap: var(--k-space-2);
}
.fetch-cell__muted {
  color: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
  line-height: var(--k-text-sm-lh);
}
/* A script's message can be long: three lines here, all of it in the tooltip. */
.fetch-cell__reason {
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 3;
  overflow: hidden;
  overflow-wrap: anywhere;
}
.fetch-cell__spinner {
  animation: fetch-spin calc(var(--k-duration-slow) * 4) linear infinite;
}
@keyframes fetch-spin {
  to {
    transform: rotate(1turn);
  }
}
/* A static indicator under reduced motion (UX-DESIGN-SYSTEM 7). */
@media (prefers-reduced-motion: reduce) {
  .fetch-cell__spinner {
    animation: none;
  }
}
</style>
