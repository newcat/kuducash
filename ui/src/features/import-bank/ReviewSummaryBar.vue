<script setup lang="ts">
import { computed, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ReviewSummaryDto } from '@/api/generated/types'
import OButton from '@/design-system/components/OButton.vue'
import { useFormat } from '@/i18n/context'
import { formatDate } from '@/i18n/format/date'
import type { CommodityView } from '@/i18n/format/commodity'
import { formatMoney } from '@/i18n/format/money'
import { formatDecimal } from '@/i18n/format/number'

/**
 * The summary bar (FEAT-IMPORT-BANK 5.6): the counts, what is ready, the money in and out
 * of the ready lines and, when the file states a closing balance, what the account will be
 * after this import. A difference is shown neutrally: lines may still need a category.
 */
const props = defineProps<{
  summary: ReviewSummaryDto
  accountName: string
  commodity: CommodityView
  /** The import is running or can't be started now (offline). */
  busy?: boolean
}>()
const emit = defineEmits<{ commit: [] }>()
const { t } = useI18n()
const format = useFormat()
const hintId = useId()

const n = (value: number) => formatDecimal(String(value), format.value.formats, 0)
const money = (v: string) => formatMoney(v, props.commodity, format.value)
const canCommit = computed(() => props.summary.ready > 0 && !props.busy)
</script>

<template>
  <section class="summary" :aria-label="t('import_bank.summary.label')">
    <p class="summary__counts">
      {{
        t('import_bank.summary.lines', {
          lines: n(summary.lines),
          new: n(summary.new),
          matches: n(summary.matches),
          already: n(summary.already_imported),
        })
      }}
    </p>
    <p v-if="summary.suggested > 0" class="summary__suggested">
      {{
        t(
          'import_bank.summary.suggested',
          { n: n(summary.suggested), m: n(summary.to_check) },
          summary.suggested,
        )
      }}
    </p>
    <p class="summary__ready" aria-live="polite">
      <strong>{{ t('import_bank.summary.ready', { n: n(summary.ready) }) }}</strong>
      <span class="summary__money">{{
        t('import_bank.summary.money', {
          in: money(summary.money_in),
          out: money(summary.money_out),
        })
      }}</span>
    </p>
    <p v-if="summary.closing" class="summary__closing">
      {{
        t('import_bank.summary.closing', {
          balance: money(summary.closing.statement),
          date: formatDate(summary.closing.date, format, 'medium'),
          account: accountName,
          after: money(summary.closing.after_import),
        })
      }}
    </p>
    <div class="summary__action">
      <OButton
        variant="primary"
        :disabled="!canCommit"
        :aria-describedby="summary.ready === 0 ? hintId : undefined"
        @click="emit('commit')"
        >{{ t('import_bank.summary.commit') }}</OButton
      >
      <p v-if="summary.ready === 0" :id="hintId" class="summary__hint">
        {{ t('import_bank.summary.nothing_ready') }}
      </p>
    </div>
  </section>
</template>

<style scoped>
.summary {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-2);
}
.summary p {
  margin: 0;
}
.summary__money {
  margin-inline-start: var(--o-space-4);
  color: var(--o-color-text-muted);
}
.summary__action {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--o-space-4);
}
.summary__hint {
  color: var(--o-color-text-muted);
}
</style>
