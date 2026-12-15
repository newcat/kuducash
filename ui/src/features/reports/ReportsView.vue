<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import type { ReportPeriodDto } from '@/api/generated/types'
import { localToday, useAllCommodities, useBookOverview } from '@/api/queries'
import { useCommandRegistry } from '@/commands/registry'
import KRadioGroup from '@/design-system/components/KRadioGroup.vue'
import KTabs from '@/design-system/components/KTabs.vue'
import ViewHeader from '@/shell/ViewHeader.vue'
import { usePrefsStore } from '@/stores/prefs'
import { useShellStore } from '@/stores/shell'
import { REPORT_BODIES } from './bodies'
import { reportsViewCommands } from './commands'
import PeriodControl from './PeriodControl.vue'
import { rememberReport } from './state'
import { isReportId, parseReportUrl, reportQuery, REPORT_IDS, type ReportId } from './url'

/**
 * The Reports area (FEAT-REPORTS-BASIC 1): header, the four reports as tabs, the period control,
 * the Chart / Table toggle and the book's currency. The report itself is `REPORT_BODIES[report]`
 * (see bodies.ts).
 */
const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const prefs = usePrefsStore()
const shell = useShellStore()
const registry = useCommandRegistry()
const overview = useBookOverview()
const commodities = useAllCommodities()
// Read again when the window is used again, so a view left open past midnight uses the new date.
const today = ref(localToday())
const refreshToday = (): void => {
  const now = localToday()
  if (now !== today.value) today.value = now
}
onMounted(() => {
  window.addEventListener('focus', refreshToday)
  document.addEventListener('visibilitychange', refreshToday)
})
onBeforeUnmount(() => {
  window.removeEventListener('focus', refreshToday)
  document.removeEventListener('visibilitychange', refreshToday)
})

const report = computed<ReportId>(() => {
  const r = route.params.report
  return isReportId(r) ? r : 'net-worth'
})
const url = computed(() => parseReportUrl(route.query))
const tabs = computed(() =>
  REPORT_IDS.map((value) => ({ value, label: t(`reports.tab.${value.replaceAll('-', '_')}`) })),
)

/** Switching reports keeps the period; side and category belong to one report. */
function open(next: ReportId): void {
  if (next === report.value) return
  void router.push({
    path: `/reports/${next}`,
    query: reportQuery({ ...url.value, side: 'spending', category: null }, next),
  })
}
function setPeriod(period: ReportPeriodDto): void {
  void router.replace({
    path: route.path,
    query: reportQuery({ ...url.value, period }, report.value),
  })
}

// The last report and period of this book on this device (2.5).
watch(
  [report, url],
  ([r, u]) => {
    if (shell.state.kind === 'open') rememberReport(shell.state.book.book_id, r, u)
  },
  { immediate: true },
)

const fiscalStart = computed(() => overview.data.value?.settings.fiscal_year_start ?? '01-01')
const currency = computed(() => {
  const id = overview.data.value?.settings.default_currency
  return (commodities.data.value ?? []).find((c) => c.id === id)?.symbol ?? null
})

const views = computed(() => [
  { value: 'chart' as const, label: t('reports.view.chart') },
  { value: 'table' as const, label: t('reports.view.table') },
])
const view = computed({
  get: () => prefs.prefs.reportView,
  set: (v) => {
    prefs.set('reportView', v)
  },
})

const unregister = registry.register(
  reportsViewCommands({
    view: () => prefs.prefs.reportView,
    toggle: () => {
      view.value = view.value === 'chart' ? 'table' : 'chart'
    },
  }),
)
onBeforeUnmount(unregister)
</script>

<template>
  <ViewHeader :title="t('reports.title')" />
  <div class="reports">
    <KTabs :model-value="report" :tabs="tabs" :label="t('reports.tabs')" @update:model-value="open">
      <template v-for="tab in tabs" :key="tab.value" #[tab.value]>
        <div class="reports__controls">
          <PeriodControl
            :model-value="url.period"
            :fiscal-start="fiscalStart"
            :today="today"
            @update:model-value="setPeriod"
          />
          <KRadioGroup
            v-model="view"
            class="reports__view"
            :options="views"
            :label="t('reports.view.label')"
          />
        </div>
        <p v-if="currency !== null" class="reports__currency">
          {{ t('reports.currency', { currency }) }}
        </p>
        <component
          :is="REPORT_BODIES[tab.value]"
          :period="url.period"
          :today="today"
          :side="url.side"
          :category="url.category"
          :sign="prefs.prefs.expert ? 'expert' : 'plain'"
        />
      </template>
    </KTabs>
  </div>
</template>

<style scoped>
.reports {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-4);
}
.reports__controls {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--k-space-4);
  padding-block: var(--k-space-4);
}
/* The Chart / Table toggle is one row of two options. */
.reports__view {
  flex-direction: row;
  gap: var(--k-space-5);
}
.reports__currency {
  margin: 0;
  color: var(--k-color-text-muted);
}
</style>
