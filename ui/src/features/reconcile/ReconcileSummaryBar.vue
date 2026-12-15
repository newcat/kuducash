<script setup lang="ts">
import { CircleCheck } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DecimalText, ReconcileSummaryDto } from '@/api/generated/types'
import KButton from '@/design-system/components/KButton.vue'
import KIcon from '@/design-system/components/KIcon.vue'
import { useFormat } from '@/i18n/context'
import type { CommodityView } from '@/i18n/format/commodity'
import { formatMoney } from '@/i18n/format/money'
import { tickedText } from './present'

/**
 * The summary bar (FEAT-RECONCILE 4.3): every figure comes from the core. The Difference
 * is the most prominent; at zero it reads "Balanced" in the success colour.
 */
const props = defineProps<{
  summary: ReconcileSummaryDto
  commodity: CommodityView
  /** A tick is on its way: the adjustment waits for the summary it would book. */
  busy?: boolean
}>()
defineEmits<{ adjust: [] }>()
const { t } = useI18n()
const ctx = useFormat()

const money = (v: DecimalText) => formatMoney(v, props.commodity, ctx.value)
const ticked = computed(() =>
  tickedText(props.summary, props.commodity, ctx.value, (k, p) => t(k, p ?? {})),
)
</script>

<template>
  <section class="reconcile-summary" :aria-label="t('reconcile.summary.label')">
    <dl class="reconcile-summary__figures">
      <div class="reconcile-summary__figure">
        <dt>{{ t('reconcile.summary.starting') }}</dt>
        <dd>{{ money(summary.starting) }}</dd>
      </div>
      <div class="reconcile-summary__figure">
        <dt>{{ t('reconcile.summary.ticked') }}</dt>
        <dd>{{ ticked }}</dd>
      </div>
      <div class="reconcile-summary__figure">
        <dt>{{ t('reconcile.summary.ending') }}</dt>
        <dd>{{ money(summary.ending) }}</dd>
      </div>
      <div
        class="reconcile-summary__figure reconcile-summary__difference"
        :class="{ 'reconcile-summary__difference--balanced': summary.balanced }"
        aria-live="polite"
      >
        <template v-if="summary.balanced">
          <dt class="k-visually-hidden">{{ t('reconcile.summary.difference') }}</dt>
          <dd>
            <KIcon :icon="CircleCheck" size="md" />
            <span>{{ t('reconcile.summary.balanced') }}</span>
          </dd>
        </template>
        <template v-else>
          <dt>{{ t('reconcile.summary.difference') }}</dt>
          <dd>{{ money(summary.difference) }}</dd>
        </template>
      </div>
    </dl>
    <KButton v-if="!summary.balanced" variant="ghost" :disabled="busy" @click="$emit('adjust')">
      {{ t('reconcile.adjust') }}
    </KButton>
  </section>
</template>

<style scoped>
.reconcile-summary {
  position: sticky;
  inset-block-start: 0;
  z-index: var(--k-layer-sticky);
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  justify-content: space-between;
  gap: var(--k-space-4);
  padding-block: var(--k-space-4);
  background: var(--k-color-canvas);
}
.reconcile-summary__figures {
  display: flex;
  flex-wrap: wrap;
  gap: var(--k-space-4) var(--k-space-7);
  margin: 0;
}
.reconcile-summary__figure dt {
  color: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
  line-height: var(--k-text-sm-lh);
}
.reconcile-summary__figure dd {
  margin: 0;
  font-variant-numeric: tabular-nums;
}
.reconcile-summary__difference dd {
  display: inline-flex;
  align-items: center;
  gap: var(--k-space-2);
  font-size: var(--k-text-xl);
  line-height: var(--k-text-xl-lh);
  font-weight: var(--k-weight-semibold);
}
.reconcile-summary__difference--balanced dd {
  color: var(--k-color-success);
}
</style>
