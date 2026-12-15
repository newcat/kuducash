<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AccountDto, DateText, DecimalText, SignModeDto } from '@/api/generated/types'
import { useClient } from '@/api'
import type { KuduCashError } from '@/api/errors'
import { presentError } from '@/api/present'
import { useAllCommodities, useKuduCashMutation } from '@/api/queries'
import KButton from '@/design-system/components/KButton.vue'
import KAmountInput from '@/design-system/components/KAmountInput.vue'
import KDateInput from '@/design-system/components/KDateInput.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KField from '@/design-system/components/KField.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KSkeleton from '@/design-system/components/KSkeleton.vue'
import { useFormat } from '@/i18n/context'
import { commodityView, type CommodityView } from '@/i18n/format/commodity'
import { formatDate } from '@/i18n/format/date'
import { formatMoney } from '@/i18n/format/money'
import { usePrefsStore } from '@/stores/prefs'
import { balanceLabel, expertHint } from './present'
import { useReconcileStart, useRefreshReconcile } from './queries'

/**
 * "Reconcile {account}" (FEAT-RECONCILE 3): the statement's date and ending balance, the
 * starting point, and the changed-starting-point warning. Continue saves the statement.
 */
const props = defineProps<{ account: AccountDto }>()
const emit = defineEmits<{ continued: []; showChanges: [since: number]; close: [] }>()
const i18n = useI18n()
const { t } = i18n
const client = useClient()
const ctx = useFormat()
const prefs = usePrefsStore()
const commodities = useAllCommodities()
const refresh = useRefreshReconcile()

const expert = computed(() => prefs.prefs.expert)
const sign = computed<SignModeDto>(() => (expert.value ? 'expert' : 'plain'))
const start = useReconcileStart(
  computed(() => props.account.id),
  sign,
)
const view = computed<CommodityView>(() => {
  const c = (commodities.data.value ?? []).find((x) => x.id === props.account.commodity)
  return c ? commodityView(c) : { kind: 'currency', code: 'XXX', scale: 2 }
})

const open = ref(true)
const date = ref<DateText | null>(null)
const balance = ref<DecimalText | null>(null)
const balanceValid = ref(true)
/** The defaults arrive once; the user's edits are kept after that. */
watch(
  () => start.data.value,
  (s) => {
    if (s === undefined) return
    date.value = s.default_date
    balance.value = s.field_balance
  },
  { immediate: true },
)

const money = (v: DecimalText) => formatMoney(v, view.value, ctx.value)
const startingPoint = computed(() => {
  const s = start.data.value
  if (!s) return ''
  return s.last
    ? t('reconcile.start.from', {
        amount: money(s.reconciled_balance),
        date: formatDate(s.last.date, ctx.value, 'medium'),
      })
    : t('reconcile.start.none', { amount: money(s.reconciled_balance) })
})
const changed = computed(() => {
  const c = start.data.value?.changed
  return c ? t('reconcile.changed', { was: money(c.was), now: money(c.now) }) : null
})
const label = computed(() => t(balanceLabel(props.account, expert.value)))
const hint = computed(() =>
  expert.value
    ? (expertHint(balance.value, props.account, view.value, ctx.value, (k, p) => t(k, p ?? {})) ??
      undefined)
    : undefined,
)

const save = useKuduCashMutation({
  mutationFn: (input: { date: DateText; balance: DecimalText }) =>
    client.call('start_reconciliation', {
      account: props.account.id,
      input: { ...input, sign: sign.value },
    }),
})
const error = ref<string | null>(null)
const ready = computed(
  () =>
    date.value !== null && balance.value !== null && balanceValid.value && !save.isPending.value,
)

async function submit() {
  if (!ready.value || date.value === null || balance.value === null) return
  error.value = null
  try {
    await save.mutateAsync({ date: date.value, balance: balance.value })
    await refresh()
    emit('continued')
  } catch (e) {
    error.value = presentError(
      e as KuduCashError,
      (k, p) => t(k, p ?? {}),
      (k) => i18n.te(k),
    ).message
  }
}
function showChanges() {
  const since = start.data.value?.since
  if (since === null || since === undefined) return
  open.value = false
  emit('showChanges', since)
}
function onOpen(value: boolean) {
  open.value = value
  if (!value) emit('close')
}
const title = computed(() => t('reconcile.heading', { account: props.account.name }))
</script>

<template>
  <KDialog :open="open" :title="title" @update:open="onOpen">
    <KSkeleton v-if="start.isPending.value" :rows="3" />
    <KInlineMessage v-else-if="start.isError.value" tone="danger">
      {{
        presentError(
          start.error.value as KuduCashError,
          (k, p) => t(k, p ?? {}),
          (k) => i18n.te(k),
        ).message
      }}
    </KInlineMessage>
    <form v-else class="statement" novalidate @submit.prevent="submit">
      <KInlineMessage v-if="changed" tone="warning">
        {{ changed }}
        <template v-if="start.data.value?.since !== null" #action>
          <KButton @click="showChanges">{{ t('reconcile.show_changes') }}</KButton>
        </template>
      </KInlineMessage>
      <KField :label="t('reconcile.dialog.date')">
        <KDateInput v-model="date" :label="t('reconcile.dialog.date')" />
      </KField>
      <KField :label="label" v-bind="hint ? { hint } : {}">
        <KAmountInput
          v-model="balance"
          :commodity="view"
          :label="label"
          @update:valid="balanceValid = $event"
        />
      </KField>
      <p class="statement__start">{{ startingPoint }}</p>
      <KInlineMessage v-if="error" tone="danger">{{ error }}</KInlineMessage>
      <footer class="statement__footer">
        <KButton @click="onOpen(false)">{{ t('reconcile.dialog.cancel') }}</KButton>
        <KButton variant="primary" type="submit" :disabled="!ready">
          {{ t('reconcile.dialog.continue') }}
        </KButton>
      </footer>
    </form>
  </KDialog>
</template>

<style scoped>
.statement {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-5);
}
.statement__start {
  margin: 0;
  color: var(--k-color-text-muted);
}
.statement__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
}
</style>
