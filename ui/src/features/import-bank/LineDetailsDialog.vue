<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { LineRowDto } from '@/api/generated/types'
import OButton from '@/design-system/components/OButton.vue'
import ODialog from '@/design-system/components/ODialog.vue'
import { useFormat } from '@/i18n/context'
import { formatDate } from '@/i18n/format/date'
import type { CommodityView } from '@/i18n/format/commodity'
import { formatMoney } from '@/i18n/format/money'
import { NONE } from './present'

/** All of a line's fields from the file, read-only (FEAT-IMPORT-BANK 5.8). */
const props = defineProps<{
  line: LineRowDto
  commodity: CommodityView
  /** Expert mode adds the number and the bank reference. */
  expert: boolean
  reason: string | null
}>()
const emit = defineEmits<{ close: [] }>()
const { t } = useI18n()
const format = useFormat()
const open = computed({
  get: () => true,
  set: (v: boolean) => {
    if (!v) emit('close')
  },
})
const fields = computed(() => {
  const l = props.line
  const rows: [string, string][] = [
    [
      t('import_bank.details.date'),
      l.date === null ? NONE : formatDate(l.date, format.value, 'medium'),
    ],
    [
      t('import_bank.details.amount'),
      l.amount === null ? NONE : formatMoney(l.amount, props.commodity, format.value),
    ],
    [t('import_bank.details.description'), l.description],
    [t('import_bank.details.payment_text'), l.payment_text],
  ]
  if (props.expert) {
    rows.push([t('import_bank.details.number'), l.number ?? ''])
    rows.push([t('import_bank.details.bank_ref'), l.bank_ref ?? ''])
  }
  if (props.reason !== null) rows.push([t('import_bank.details.reason'), props.reason])
  return rows.filter(([, v]) => v !== '')
})
</script>

<template>
  <ODialog v-model:open="open" :title="t('import_bank.details.title')">
    <dl class="details">
      <template v-for="[label, value] in fields" :key="label">
        <dt>{{ label }}</dt>
        <dd>{{ value }}</dd>
      </template>
    </dl>
    <footer class="details__footer">
      <OButton variant="primary" @click="emit('close')">{{
        t('import_bank.details.close')
      }}</OButton>
    </footer>
  </ODialog>
</template>

<style scoped>
.details {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: var(--o-space-2) var(--o-space-5);
  margin: 0 0 var(--o-space-5);
}
.details dt {
  color: var(--o-color-text-muted);
}
.details dd {
  margin: 0;
  overflow-wrap: anywhere;
}
.details__footer {
  display: flex;
  justify-content: flex-end;
}
</style>
