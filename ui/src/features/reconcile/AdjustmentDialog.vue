<script setup lang="ts">
import { useQuery } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AccountDto, ReconcileSummaryDto } from '@/api/generated/types'
import { useClient } from '@/api'
import { presentError } from '@/api/present'
import { OcashError } from '@/api/errors'
import { useAllAccounts, useOcashMutation } from '@/api/queries'
import OButton from '@/design-system/components/OButton.vue'
import OCombobox from '@/design-system/components/OCombobox.vue'
import ODialog from '@/design-system/components/ODialog.vue'
import OField from '@/design-system/components/OField.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OTextInput from '@/design-system/components/OTextInput.vue'
import { useFormat } from '@/i18n/context'
import type { CommodityView } from '@/i18n/format/commodity'
import { formatDate } from '@/i18n/format/date'
import { formatMoney } from '@/i18n/format/money'
import { usePrefsStore } from '@/stores/prefs'

/**
 * Add an adjustment… (FEAT-RECONCILE 5.3): books the difference the core computes as a
 * ticked transaction on the statement date. ocash never books a difference by itself.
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

const save = useOcashMutation({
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
    if (e instanceof OcashError && e.code === 'reconcile.difference_changed') emit('stale')
    error.value = presentError(
      e as OcashError,
      (k, p) => t(k, p ?? {}),
      (k) => i18n.te(k),
    ).message
  }
}
</script>

<template>
  <ODialog v-model:open="open" :title="t('reconcile.adjustment.title')">
    <form class="adjustment" novalidate @submit.prevent="submit">
      <p class="adjustment__question">{{ question }}</p>
      <OField :label="t('reconcile.adjustment.category')">
        <OCombobox
          v-model="category"
          :options="options"
          :label="t('reconcile.adjustment.category')"
        />
      </OField>
      <OField :label="t('reconcile.adjustment.description')">
        <OTextInput v-model="description" />
      </OField>
      <p class="adjustment__date">{{ dated }}</p>
      <OInlineMessage v-if="error" tone="danger">{{ error }}</OInlineMessage>
      <footer class="adjustment__footer">
        <OButton @click="open = false">{{ t('reconcile.adjustment.cancel') }}</OButton>
        <OButton variant="primary" type="submit" :disabled="!ready" :pending="save.isPending.value">
          {{ t('reconcile.adjustment.save') }}
        </OButton>
      </footer>
    </form>
  </ODialog>
</template>

<style scoped>
.adjustment {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-5);
}
.adjustment__question {
  margin: 0;
}
.adjustment__date {
  margin: 0;
  color: var(--o-color-text-muted);
}
.adjustment__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--o-space-3);
}
</style>
