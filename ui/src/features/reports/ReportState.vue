<script setup lang="ts">
import { computed, type Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { useCommandRegistry } from '@/commands/registry'
import KButton from '@/design-system/components/KButton.vue'
import KEmptyState from '@/design-system/components/KEmptyState.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KPending from '@/design-system/components/KPending.vue'
import KSkeleton from '@/design-system/components/KSkeleton.vue'
import { useDelayedFlag } from '@/design-system/components/pending'
import { usePrefsStore } from '@/stores/prefs'
import type { KuduCashError } from '@/api/errors'
import { useChartHeight } from './charts/height'
import { DEFAULT_PERIOD, isReportId, parseReportUrl, reportQuery } from './url'

/**
 * The states every report shares (FEAT-REPORTS-BASIC 9): empty book, empty period, loading,
 * error. The slot is the report itself and shows only when there is something to draw. While a
 * new period loads the old report stays, dimmed.
 */
const props = defineProps<{
  query: {
    data: Ref<
      { kind: 'empty_book' } | { kind: 'ready'; report: { empty_period: boolean } } | undefined
    >
    isError: Ref<boolean>
    error: Ref<KuduCashError | null>
    isFetching: Ref<boolean>
    isPlaceholderData: Ref<boolean>
    refetch: () => unknown
  }
}>()

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const registry = useCommandRegistry()

const data = computed(() => props.query.data.value)
const emptyBook = computed(() => data.value?.kind === 'empty_book')
const emptyPeriod = computed(() => data.value?.kind === 'ready' && data.value.report.empty_period)
const ready = computed(() => data.value?.kind === 'ready' && !data.value.report.empty_period)
/** The core refused the period or category itself (e.g. a remembered fiscal period): retrying can't help. */
const refused = computed(() => props.query.error.value?.code.startsWith('report.') ?? false)
const failed = computed(() => props.query.isError.value)
const loading = computed(() => data.value === undefined && !failed.value)
const dimmed = computed(() => props.query.isPlaceholderData.value)
const showPending = useDelayedFlag(computed(() => props.query.isFetching.value))

const prefs = usePrefsStore()
const chartHeight = useChartHeight()
const skeletonStyle = computed(() => ({ blockSize: `${String(chartHeight.value)}px` }))
const showChartSkeleton = computed(() => prefs.prefs.reportView === 'chart')

const addTransaction = computed(() => registry.byId('transaction.new'))

const allTime = computed(() => parseReportUrl(route.query).period.kind === 'all_time')

/** Keeps the report and its side and category; only the period widens. */
function showAllTime(): void {
  const id = route.params.report
  if (!isReportId(id)) return
  void router.replace({
    path: route.path,
    query: reportQuery({ ...parseReportUrl(route.query), period: { kind: 'all_time' } }, id),
  })
}

/** Back to the default period, without the category that may no longer exist. */
function showDefault(): void {
  const id = route.params.report
  if (!isReportId(id)) return
  void router.replace({
    path: route.path,
    query: reportQuery(
      { ...parseReportUrl(route.query), period: DEFAULT_PERIOD, category: null },
      id,
    ),
  })
}
</script>

<template>
  <div class="report-state" :aria-busy="loading || dimmed">
    <KInlineMessage v-if="failed && refused" tone="info">
      {{ t('reports.refused') }}
      <template #action>
        <KButton @click="showDefault">{{ t('reports.show_default') }}</KButton>
      </template>
    </KInlineMessage>
    <KInlineMessage v-else-if="failed" tone="danger">
      {{ t('reports.error') }}
      <template #action>
        <KButton @click="void props.query.refetch()">{{ t('shell.fatal.retry') }}</KButton>
      </template>
    </KInlineMessage>
    <KPending v-if="showPending" />
    <div
      v-if="loading && showChartSkeleton"
      class="report-state__skeleton"
      :style="skeletonStyle"
      data-testid="report-skeleton"
    >
      <KSkeleton :rows="12" />
    </div>
    <KSkeleton v-else-if="loading" :rows="8" />
    <KEmptyState v-else-if="emptyBook" :title="t('reports.empty_book')" text="">
      <template #actions>
        <KButton
          variant="primary"
          :disabled="!(addTransaction?.available() ?? false)"
          @click="void addTransaction?.run()"
          >{{ t('command.transaction.new') }}</KButton
        >
      </template>
    </KEmptyState>
    <KEmptyState v-else-if="emptyPeriod" :title="t('reports.empty')" text="">
      <template v-if="!allTime" #actions>
        <KButton @click="showAllTime">{{ t('reports.show_all_time') }}</KButton>
      </template>
    </KEmptyState>
    <div v-else-if="ready" :class="{ 'report-state__old': dimmed }">
      <slot />
    </div>
  </div>
</template>

<style scoped>
.report-state {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-4);
}
/* The previous period's report, until the new one arrives. */
.report-state__skeleton {
  overflow: hidden;
}
.report-state__old {
  opacity: 0.5;
}
</style>
