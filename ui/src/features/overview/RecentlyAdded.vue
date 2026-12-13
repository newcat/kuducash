<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import type { DateText, SearchResultRowDto } from '@/api/generated/types'
import OButton from '@/design-system/components/OButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OTable from '@/design-system/components/OTable.vue'
import type { OColumn } from '@/design-system/components/table'
import { useResultCells } from '@/features/search/cells'
import { openPath, searchColumns } from '@/features/search/present'
import { useSearchSession } from '@/features/search/session'
import { DEFAULT_SEARCH_URL } from '@/features/search/url'
import { useRecentTransactions } from './queries'

/**
 * Recently added (FEAT-OVERVIEW 4): the last transactions entered, whatever their date, in the
 * same columns as Search, and a link to all of them.
 */
const props = defineProps<{ today: DateText }>()
const { t } = useI18n()
const router = useRouter()
const session = useSearchSession()
const recent = useRecentTransactions(props.today)

const { header, cell } = useResultCells({
  filtered: ref(false),
  scope: ref<ReadonlySet<string>>(new Set()),
})
const columns = computed<OColumn<SearchResultRowDto>[]>(() =>
  searchColumns({ filtered: false, category: false }).map((c) => ({
    id: c,
    header: header(c),
    cell: (r) => cell(c, r),
    ...(c === 'date' ? { width: 'calc(var(--o-space-9) * 2)' } : {}),
    ...(c === 'status' ? { width: 'var(--o-space-9)' } : {}),
    ...(c === 'amount' ? { numeric: true, width: 'calc(var(--o-space-9) * 2)' } : {}),
    ...(c === 'description' ? { minWidth: 'calc(var(--o-space-9) * 4)' } : {}),
    ...(c === 'from' || c === 'to' || c === 'other'
      ? { minWidth: 'calc(var(--o-space-9) * 2)' }
      : {}),
  })),
)

const failed = computed(() => recent.isError.value && recent.data.value === undefined)
const rows = computed(() => recent.data.value ?? [])
const selected = ref<string | null>(null)

function open(r: SearchResultRowDto): void {
  void router.push(openPath(r))
}
function showAll(): void {
  void session.open('', DEFAULT_SEARCH_URL)
}
</script>

<template>
  <section aria-labelledby="recent-title" class="recent">
    <h2 id="recent-title" class="recent__title">{{ t('overview.recent.title') }}</h2>
    <OInlineMessage v-if="failed" tone="info">
      {{ t('overview.recent.error') }}
      <template #action>
        <OButton @click="void recent.refetch()">{{ t('shell.fatal.retry') }}</OButton>
      </template>
    </OInlineMessage>
    <template v-else-if="rows.length > 0">
      <OTable
        :rows="rows"
        :columns="columns"
        :row-key="(r: SearchResultRowDto) => r.transaction"
        :label="t('overview.recent.title')"
        :selected="selected"
        :muted="(r: SearchResultRowDto) => r.upcoming"
        @select="(k: string) => (selected = k)"
        @activate="open"
      />
      <div>
        <OButton variant="ghost" @click="showAll">{{ t('overview.recent.show_all') }}</OButton>
      </div>
    </template>
  </section>
</template>

<style scoped>
.recent {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-3);
}
.recent__title {
  margin: 0;
  font-size: var(--o-text-sm);
  font-weight: var(--o-weight-medium);
  color: var(--o-color-text-muted);
}
</style>
