<script setup lang="ts">
import { useQuery } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AccountDto, ReconcileSummaryDto } from '@/api/generated/types'
import { useClient } from '@/api'
import { presentError } from '@/api/present'
import { KuduCashError } from '@/api/errors'
import { useAllAccounts, useKuduCashMutation } from '@/api/queries'
import KButton from '@/design-system/components/KButton.vue'
import KCombobox from '@/design-system/components/KCombobox.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KField from '@/design-system/components/KField.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KTextInput from '@/design-system/components/KTextInput.vue'
import { useFormat } from '@/i18n/context'
import type { CommodityView } from '@/i18n/format/commodity'
import { formatDate } from '@/i18n/format/date'
import { formatMoney } from '@/i18n/format/money'
import { usePrefsStore } from '@/stores/prefs'

/**
 * Add an adjustment… (FEAT-RECONCILE 5.3): books the difference the core computes as a
 * ticked transaction on the statement date. KuduCash never books a difference by itself.
 */
const props = defineProps<{
  account: AccountDto
  summary: ReconcileSummaryDto
  commodity: CommodityView
  includeLater: boolean
}>()
const emit = defineEmits<{
  close: []
  saved: []
  /** The difference changed since it was shown: the view refetches its summary. */
  stale: []
}>()
const i18n = useI18n()
const { t } = i18n
const client = useClient()
const ctx = useFormat()
const prefs = usePrefsStore()
const accounts = useAllAccounts()

const open = computed({
  get: () => true,
  set: (v: boolean) => {
    if (!v) emit('close')
  },
})
// Only the categories the core accepts for an adjustment (decision 9).
const targets = useQuery({
  queryKey: ['account_targets', props.account.id, 'reconcile_adjustment'] as const,
  queryFn: () =>
    client.call('account_targets', { id: props.account.id, purpose: 'reconcile_adjustment' }),
})
const options = computed(() => {
  const allowed = new Set(targets.data.value ?? [])
  return (accounts.data.value ?? [])
    .filter((a) => allowed.has(a.id))
    .map((a) => ({ value: a.id, label: a.name }))
    .sort((a, b) => a.label.localeCompare(b.label, prefs.language))
})
const category = ref<string | null>(null)
const description = ref(t('reconcile.adjustment.default_description'))

const question = computed(() =>
  t('reconcile.adjustment.question', {
    amount: formatMoney(props.summary.difference, props.commodity, ctx.value),
  }),
)
const dated = computed(() =>
  t('reconcile.adjustment.dated', {
    date: formatDate(props.summary.statement.date, ctx.value, 'medium'),
  }),
)

const save = useKuduCashMutation({
  mutationFn: (category: string) =>
    client.call('add_reconcile_adjustment', {
      account: props.account.id,
      category,
      description: description.value.trim(),
      include_later: props.includeLater,
      // The amount the question shows; the core books nothing else.
      expected_difference: props.summary.difference,
    }),
})
const error = ref<string | null>(null)
const ready = computed(
  () => category.value !== null && description.value.trim() !== '' && !save.isPending.value,
)
async function submit() {
  if (!ready.value || category.value === null) return
  error.value = null
  try {
    await save.mutateAsync(category.value)
    emit('saved')
  } catch (e) {
    if (e instanceof KuduCashError && e.code === 'reconcile.difference_changed') emit('stale')
    error.value = presentError(
      e as KuduCashError,
      (k, p) => t(k, p ?? {}),
      (k) => i18n.te(k),
    ).message
  }
}
</script>

<template>
  <KDialog v-model:open="open" :title="t('reconcile.adjustment.title')">
    <form class="adjustment" novalidate @submit.prevent="submit">
      <p class="adjustment__question">{{ question }}</p>
      <KField :label="t('reconcile.adjustment.category')">
        <KCombobox
          v-model="category"
          :options="options"
          :label="t('reconcile.adjustment.category')"
        />
      </KField>
      <KField :label="t('reconcile.adjustment.description')">
        <KTextInput v-model="description" />
      </KField>
      <p class="adjustment__date">{{ dated }}</p>
      <KInlineMessage v-if="error" tone="danger">{{ error }}</KInlineMessage>
      <footer class="adjustment__footer">
        <KButton @click="open = false">{{ t('reconcile.adjustment.cancel') }}</KButton>
        <KButton variant="primary" type="submit" :disabled="!ready" :pending="save.isPending.value">
          {{ t('reconcile.adjustment.save') }}
        </KButton>
      </footer>
    </form>
  </KDialog>
</template>

<style scoped>
.adjustment {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-5);
}
.adjustment__question {
  margin: 0;
}
.adjustment__date {
  margin: 0;
  color: var(--k-color-text-muted);
}
.adjustment__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
}
</style>
