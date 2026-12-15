<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { StatementInfoDto } from '@/api/generated/types'
import KButton from '@/design-system/components/KButton.vue'
import { useFormat } from '@/i18n/context'
import { formatDate } from '@/i18n/format/date'

/**
 * Only one statement per import (FEAT-IMPORT-BANK 2.3): a file with several lists each
 * with its account identifier, currency, date range and number of lines.
 */
defineProps<{ statements: readonly StatementInfoDto[] }>()
const emit = defineEmits<{ pick: [index: number] }>()
const { t } = useI18n()
const format = useFormat()

function describe(s: StatementInfoDto): string {
  const parts = [s.account_ref ?? t('import_bank.picker.no_account')]
  if (s.currency) parts.push(s.currency)
  if (s.period) {
    parts.push(
      t('import_bank.picker.period', {
        from: formatDate(s.period[0], format.value, 'medium'),
        to: formatDate(s.period[1], format.value, 'medium'),
      }),
    )
  }
  parts.push(t('import_bank.picker.lines', { count: String(s.lines) }, s.lines))
  return parts.join(' · ')
}
</script>

<template>
  <div class="picker">
    <p class="picker__text">{{ t('import_bank.picker.text', { n: String(statements.length) }) }}</p>
    <ul class="picker__list" :aria-label="t('import_bank.picker.label')">
      <li v-for="s in statements" :key="s.index" class="picker__item">
        <span class="picker__label">{{ describe(s) }}</span>
        <KButton @click="emit('pick', s.index)">{{ t('import_bank.picker.choose') }}</KButton>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.picker {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-4);
}
.picker__text {
  margin: 0;
}
.picker__list {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
  margin: 0;
  padding: 0;
  list-style: none;
}
.picker__item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--k-space-4);
  padding: var(--k-space-3) var(--k-space-4);
  border: 1px solid var(--k-color-border);
  border-radius: var(--k-radius-md);
}
</style>
