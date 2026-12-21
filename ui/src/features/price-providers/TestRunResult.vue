<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DateText, TestRunDto } from '@/api/generated/types'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import { useFormat } from '@/i18n/context'
import { formatDate } from '@/i18n/format/date'
import { formatDecimal } from '@/i18n/format/number'
import { usePrefsStore } from '@/stores/prefs'
import {
  kindName,
  outcomeMessage,
  requestLine,
  warningMessage,
  type OutcomeTranslate,
} from './outcome'

/** What a test run came back with: the result, its log and its requests (FEAT-PRICE-PROVIDERS 3.4). */
const props = defineProps<{ result: TestRunDto; symbol: string }>()
const { t } = useI18n()
const ctx = useFormat()
const prefs = usePrefsStore()
const expert = computed(() => prefs.prefs.expert)

const tr: OutcomeTranslate = (key, params) => t(key, params)
const date = (d: DateText) => formatDate(d, ctx.value, 'medium')
const message = computed(() =>
  outcomeMessage(props.result.outcome, tr, {
    symbol: props.symbol,
    formatDate: date,
    formatPrice: (v) => formatDecimal(v, ctx.value.formats, v.split('.')[1]?.length ?? 0),
  }),
)
const warnings = computed(() =>
  props.result.outcome.kind === 'fetched'
    ? props.result.outcome.warnings.map((w) => warningMessage(w, tr, date))
    : [],
)
const requests = computed(() =>
  props.result.requests.map((r) => requestLine(r, tr, ctx.value.formats)),
)
</script>

<template>
  <div class="test-result" aria-live="polite">
    <KInlineMessage :tone="result.outcome.kind === 'fetched' ? 'success' : 'danger'">
      {{ message.text }}
      <span v-if="expert" class="test-result__kind">({{ kindName(result.outcome.kind) }})</span>
    </KInlineMessage>
    <p v-for="w in warnings" :key="w" class="test-result__hint">{{ w }}</p>

    <div v-if="result.log !== ''" class="test-result__block">
      <h3 class="test-result__subtitle">{{ t('price_providers.test.log') }}</h3>
      <p class="test-result__hint">{{ t('price_providers.test.log_note') }}</p>
      <pre class="test-result__log" tabindex="0">{{ result.log }}</pre>
    </div>

    <div class="test-result__block">
      <h3 class="test-result__subtitle">{{ t('price_providers.test.requests') }}</h3>
      <ul v-if="requests.length > 0" class="test-result__requests">
        <li v-for="(line, i) in requests" :key="i">{{ line }}</li>
      </ul>
      <p v-else class="test-result__hint">{{ t('price_providers.test.no_requests') }}</p>
    </div>
  </div>
</template>

<style scoped>
.test-result,
.test-result__block {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-2);
}
.test-result__hint {
  margin: 0;
  color: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
}
.test-result__subtitle {
  margin: 0;
  font-size: var(--k-text-md);
}
.test-result__kind {
  color: var(--k-color-text-muted);
}
.test-result__log {
  margin: 0;
  padding: var(--k-space-3);
  max-block-size: calc(var(--k-space-9) * 4);
  overflow: auto;
  font-family: var(--k-font-mono);
  font-size: var(--k-text-sm);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  background: var(--k-color-surface-sunken);
  border: 1px solid var(--k-color-border);
  border-radius: var(--k-radius-md);
}
.test-result__requests {
  margin: 0;
  padding-inline-start: var(--k-space-5);
  font-family: var(--k-font-mono);
  font-size: var(--k-text-sm);
}
</style>
