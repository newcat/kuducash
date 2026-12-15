<script setup lang="ts">
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { DateText } from '@/api/generated/types'
import { presentError } from '@/api/present'
import { localToday } from '@/api/queries'
import KButton from '@/design-system/components/KButton.vue'
import KConfirmDialog from '@/design-system/components/KConfirmDialog.vue'
import KDateInput from '@/design-system/components/KDateInput.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KField from '@/design-system/components/KField.vue'
import { useToast } from '@/design-system/components/toast'
import { useFormat } from '@/i18n/context'
import { numberFormat } from '@/i18n/format/cache'
import { formatDate } from '@/i18n/format/date'
import { debounce } from '@/lib/debounce'
import { useFailureReport } from '@/shell/session'
import { useConnectionStore } from '@/stores/connection'
import { zonedMidnight } from './filters'
import { defaultShortenDate, useShortenHistory } from './shorten'

/** Shorten history in two steps: choose a date, then confirm (FEAT-HISTORY 7). */
const i18n = useI18n()
const { t } = i18n
const client = useClient()
const queryClient = useQueryClient()
const ctx = useFormat()
const toast = useToast()
const report = useFailureReport()
const connection = useConnectionStore()
const shorten = useShortenHistory()

const today = localToday()
const date = ref<DateText | null>(defaultShortenDate(today))
/** The date the count is asked for, after typing pauses (NFR-PERFORMANCE 3.4). */
const counted = ref<DateText | null>(date.value)
const settle = debounce((d: DateText | null) => {
  counted.value = d
}, 200)
watch(date, (d) => {
  settle(d)
})
onBeforeUnmount(() => {
  settle.cancel()
})
// Each opening starts from the default date.
watch(
  () => shorten.stage,
  (s, before) => {
    if (s === 'choose' && before === 'closed') {
      date.value = defaultShortenDate(today)
      counted.value = date.value
    }
  },
)

const future = computed(() => date.value !== null && date.value > today)
const valid = computed(() => counted.value !== null && counted.value <= today)
const count = useQuery<number, KuduCashError>({
  queryKey: computed(() => ['history_count_before', counted.value] as const),
  queryFn: () => {
    const before = counted.value ?? today
    // The user's local midnight of the date (FEAT-HISTORY 7.2; NFR-I18N 5.3).
    return client.call('history_count_before', { before, cutoff: zonedMidnight(before) })
  },
  enabled: computed(() => shorten.stage === 'choose' && valid.value),
})
const countText = computed(() => {
  const n = count.data.value
  if (n === undefined || future.value) return ''
  if (n === 0) return t('history.shorten.none')
  return t(
    'history.shorten.count',
    { count: numberFormat(ctx.value.formats, { maximumFractionDigits: 0 }).format(n) },
    n,
  )
})
const canContinue = computed(
  () =>
    !future.value &&
    date.value !== null &&
    date.value === counted.value &&
    (count.data.value ?? 0) > 0 &&
    !count.isFetching.value,
)

const chooseOpen = computed({
  get: () => shorten.stage === 'choose',
  set: (v) => {
    if (!v) shorten.close()
  },
})
const dateText = computed(() => (date.value ? formatDate(date.value, ctx.value, 'medium') : ''))

function proceed(): void {
  if (canContinue.value) shorten.stage = 'confirm'
}

async function run(): Promise<void> {
  const before = date.value
  shorten.close()
  if (!before) return
  if (connection.readOnly) {
    report(new KuduCashError(connection.blockedCode))
    return
  }
  shorten.compacting = true
  shorten.error = null
  try {
    const done = await client.call('compact_history', { before, cutoff: zonedMidnight(before) })
    const removed = done.value.removed
    toast.show({
      text: t(
        'history.shorten.done',
        { count: numberFormat(ctx.value.formats, { maximumFractionDigits: 0 }).format(removed) },
        removed,
      ),
      tone: 'success',
    })
    // Every query may show history: the list, its end line, undo's preview.
    await queryClient.invalidateQueries()
  } catch (e) {
    const err = KuduCashError.from(e)
    if (err.code === 'app.backup_failed') {
      shorten.error = presentError(
        err,
        (k, p) => t(k, p ?? {}),
        (k) => i18n.te(k),
      ).message
    } else report(err)
  } finally {
    shorten.compacting = false
  }
}
</script>

<template>
  <KDialog v-model:open="chooseOpen" :title="t('history.shorten.title')">
    <form class="shorten-form" novalidate @submit.prevent="proceed">
      <KField
        :label="t('history.shorten.date')"
        v-bind="future ? { error: t('history.shorten.future') } : {}"
      >
        <KDateInput v-model="date" :label="t('history.shorten.date')" />
      </KField>
      <p class="shorten-form__count" aria-live="polite">{{ countText }}</p>
      <div class="shorten-form__actions">
        <KButton type="submit" variant="primary" :disabled="!canContinue">{{
          t('history.shorten.continue')
        }}</KButton>
        <KButton variant="ghost" @click="shorten.close()">{{
          t('history.shorten.cancel')
        }}</KButton>
      </div>
    </form>
  </KDialog>
  <KConfirmDialog
    :open="shorten.stage === 'confirm'"
    :title="t('history.shorten.confirm_title', { date: dateText })"
    :consequence="t('history.shorten.confirm_text', { date: dateText })"
    :confirm-label="t('history.shorten.confirm')"
    @confirm="run"
    @cancel="shorten.close()"
  />
</template>

<style scoped>
.shorten-form {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-4);
}
.shorten-form__count {
  margin: 0;
  min-block-size: var(--k-text-body-lh);
}
.shorten-form__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--k-space-3);
}
</style>
