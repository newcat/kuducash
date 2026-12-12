<script setup lang="ts">
import { Check, Lock } from '@lucide/vue'
import Decimal from 'decimal.js'
import {
  computed,
  h,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  shallowRef,
  watch,
  type VNode,
} from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import type {
  AccountDto,
  MoneyDto,
  SearchCriteriaDto,
  SearchResultRowDto,
} from '@/api/generated/types'
import { localToday, useAllAccounts, useAllCommodities, useBookOverview } from '@/api/queries'
import { useCommandRegistry } from '@/commands/registry'
import OBadge from '@/design-system/components/OBadge.vue'
import OButton from '@/design-system/components/OButton.vue'
import OContextMenu from '@/design-system/components/OContextMenu.vue'
import ODate from '@/design-system/components/ODate.vue'
import OEmptyState from '@/design-system/components/OEmptyState.vue'
import OIcon from '@/design-system/components/OIcon.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OMenu from '@/design-system/components/OMenu.vue'
import OPending from '@/design-system/components/OPending.vue'
import OSkeleton from '@/design-system/components/OSkeleton.vue'
import OTable from '@/design-system/components/OTable.vue'
import OTooltip from '@/design-system/components/OTooltip.vue'
import type { MenuItem } from '@/design-system/components/menu'
import { useDelayedFlag } from '@/design-system/components/pending'
import type { OColumn } from '@/design-system/components/table'
import { fullName, statusIcon } from '@/features/register/present'
import { parseFiscalStart, periodRange } from '@/features/register/period'
import { useFormat } from '@/i18n/context'
import { commodityView, type CommodityView } from '@/i18n/format/commodity'
import { formatMoney } from '@/i18n/format/money'
import { amountSpeech } from '@/i18n/format/speech'
import { searchTerms } from '@/lib/search-terms'
import { announce } from '@/shell/announce'
import ViewHeader from '@/shell/ViewHeader.vue'
import { useConnectionStore } from '@/stores/connection'
import { usePrefsStore } from '@/stores/prefs'
import { useShellStore } from '@/stores/shell'
import { searchViewCommands } from './commands'
import {
  notesPreview,
  openPath,
  otherAccounts,
  otherSide,
  searchColumns,
  sideCell,
  sideNames,
  sideSpeech,
  type SearchColumn,
} from './present'
import { useSearchPages, useSearchTotal } from './queries'
import ResultNotes from './ResultNotes.vue'
import ResultText from './ResultText.vue'
import SearchCriteria from './SearchCriteria.vue'
import SearchTotal from './SearchTotal.vue'
import { useSearchSession } from './session'
import {
  DEFAULT_SEARCH_URL,
  filtersSet as urlFiltersSet,
  nextSort,
  parseSearchUrl,
  searchQuery,
  type SearchUrl,
} from './url'

/** The search view (FEAT-SEARCH): criteria, the total, and the results as a table. */
const { t } = useI18n()
const tr = (key: string, params?: Record<string, unknown>) => t(key, params ?? {})
const route = useRoute()
const router = useRouter()
const prefs = usePrefsStore()
const registry = useCommandRegistry()
const shell = useShellStore()
const connection = useConnectionStore()
const session = useSearchSession()
const ctx = useFormat()
const accounts = useAllAccounts()
const commodities = useAllCommodities()
const overview = useBookOverview()
const today = localToday()

const byId = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
const views = computed(
  () => new Map((commodities.data.value ?? []).map((c) => [c.id, commodityView(c)])),
)
const UNKNOWN: CommodityView = { kind: 'currency', code: 'XXX', scale: 2 }
const viewOf = (id: string): CommodityView => views.value.get(id) ?? UNKNOWN
const defaultCurrency = computed(() => {
  const id = overview.data.value?.settings.default_currency
  return id === undefined ? UNKNOWN : viewOf(id)
})
const expert = computed(() => prefs.prefs.expert)

// --- Criteria -------------------------------------------------------------------------------

const url = computed(() => parseSearchUrl(route.query))
const amountSet = computed(() => session.amountFrom !== null || session.amountTo !== null)
const filtersSet = computed(() => urlFiltersSet(url.value, amountSet.value))
const chosen = computed<AccountDto | undefined>(() =>
  url.value.account === null ? undefined : byId.value.get(url.value.account),
)
const filtered = computed(() => chosen.value !== undefined)
const category = computed(
  () => chosen.value?.class === 'income' || chosen.value?.class === 'expense',
)

function setUrl(next: SearchUrl): void {
  void router.replace({ path: '/search', query: searchQuery(next) })
}
function update(patch: Partial<SearchUrl>): void {
  setUrl({ ...url.value, ...patch })
}
function clearFilters(): void {
  session.amountFrom = null
  session.amountTo = null
  // Close matches belongs to the text, and the order isn't a criterion (3.6, 3.8).
  setUrl({
    ...DEFAULT_SEARCH_URL,
    sort: url.value.sort,
    dir: url.value.dir,
    close: url.value.close,
  })
}
// `/` returns to this session's search, with its period and filters.
watch(
  url,
  (u) => {
    session.lastQuery = searchQuery(u)
  },
  { immediate: true },
)

/** "From can't exceed to" (3.4); the core refuses it too, so it is never sent. */
const amountError = computed(() => {
  const from = session.amountFrom
  const to = session.amountTo
  return from !== null && to !== null && new Decimal(from).gt(to) ? t('search.amount_range') : null
})

function build(): SearchCriteriaDto {
  const u = url.value
  const fiscal = parseFiscalStart(overview.data.value?.settings.fiscal_year_start)
  const range = periodRange(u.period, today, fiscal, { from: u.from, to: u.to })
  const a = chosen.value
  const children = a !== undefined && (accounts.data.value ?? []).some((x) => x.parent === a.id)
  return {
    terms: searchTerms(session.text, ctx.value.formats),
    close_matches: u.close,
    from: range.from,
    to: range.to,
    account: a === undefined ? null : { account: a.id, include_subaccounts: u.sub ?? children },
    amount_from: session.amountFrom,
    amount_to: session.amountTo,
    status: a !== undefined && !category.value ? u.status : null,
    sort: { key: u.sort, descending: u.dir === 'desc' },
    language: ctx.value.language,
    sign: expert.value ? 'expert' : 'plain',
  }
}

/**
 * The criteria the queries use. They follow the inputs once the book's accounts and settings are
 * known, but not while the amount range is invalid (the results stay) nor while the connection is
 * down (no new queries, 6.6).
 */
const criteria = shallowRef<SearchCriteriaDto | null>(null)
const ready = computed(() => accounts.data.value !== undefined && overview.data.value !== undefined)
watch(
  [build, ready, amountError, () => connection.online],
  ([next, isReady, error, online]) => {
    if (isReady && error === null && online) criteria.value = next
  },
  { immediate: true },
)

const pages = useSearchPages(criteria, today)
const total = useSearchTotal(criteria, today)
const rows = pages.rows
const hasText = computed(() => (criteria.value?.terms.length ?? 0) > 0)
const showPending = useDelayedFlag(computed(() => pages.isFetching.value || total.isFetching.value))

// --- Results --------------------------------------------------------------------------------

const names = (ids: readonly string[]) => sideNames(ids, byId.value, expert.value)
const scope = computed<ReadonlySet<string>>(() => {
  const a = chosen.value
  if (a === undefined) return new Set()
  const ids = new Set([a.id])
  if (!(criteria.value?.account?.include_subaccounts ?? false)) return ids
  for (let added = true; added;) {
    added = false
    for (const x of accounts.data.value ?? []) {
      if (x.parent !== null && ids.has(x.parent) && !ids.has(x.id)) {
        ids.add(x.id)
        added = true
      }
    }
  }
  return ids
})

function sideNode(list: readonly string[]): string | VNode {
  const cell = sideCell(names(list), tr)
  if (cell.list === null) return cell.text
  return h(OTooltip, { text: cell.list.join(', ') }, () =>
    h('span', [
      h('span', { 'aria-hidden': 'true' }, cell.text),
      h('span', { class: 'o-visually-hidden' }, sideSpeech(cell)),
    ]),
  )
}

function amountNode(m: MoneyDto, r: SearchResultRowDto, sign: 'never' | 'always'): VNode {
  const view = viewOf(m.commodity)
  if (r.voided) {
    return h('span', { class: 'search-view__amount' }, [
      h('s', { 'aria-hidden': 'true' }, formatMoney(m.amount, view, ctx.value, { sign })),
      h(
        'span',
        { class: 'o-visually-hidden' },
        t('register.voided_speech', { amount: amountSpeech(m.amount, view, ctx.value, tr) }),
      ),
    ])
  }
  const text = formatMoney(m.amount, view, ctx.value, { sign })
  return h('span', { class: 'search-view__amount' }, [
    h('span', { 'aria-hidden': 'true' }, text),
    h(
      'span',
      { class: 'o-visually-hidden' },
      amountSpeech(m.amount, view, ctx.value, tr, { sign }),
    ),
  ])
}

const header = (c: SearchColumn): string => {
  switch (c) {
    case 'date':
      return t('register.column.date')
    case 'description':
      return t('register.column.description')
    case 'from':
      return expert.value ? t('search.column.credit.expert') : t('search.column.from')
    case 'to':
      return expert.value ? t('search.column.debit.expert') : t('search.column.to')
    case 'other':
      return expert.value ? t('register.column.transfer.expert') : t('register.column.category')
    case 'status':
      return t(expert.value ? 'register.column.r.expert' : 'register.column.status')
    case 'amount':
      return t('search.column.amount')
  }
}

const cell = (c: SearchColumn, r: SearchResultRowDto): string | VNode => {
  switch (c) {
    case 'date':
      return h(ODate, { value: r.post_date })
    case 'description':
      return h('span', { class: 'search-view__description' }, [
        h('span', { class: 'search-view__line' }, [
          r.number === null ? null : `${r.number} `,
          h(ResultText, { segments: r.description }),
          r.voided ? h(OBadge, null, () => t('register.voided')) : null,
        ]),
        notesPreview(r.notes) === null
          ? null
          : h(ResultNotes, { segments: r.notes, class: 'search-view__note' }),
        r.matched_line === null
          ? null
          : h('span', { class: 'search-view__note' }, [
              h(ResultText, { segments: r.matched_line }),
            ]),
      ])
    case 'from':
      return sideNode(r.from)
    case 'to':
      return sideNode(r.to)
    case 'other':
      return sideNode(otherSide(r, scope.value))
    case 'status': {
      const s = r.status === null ? null : statusIcon(r.status)
      return s === null || s.icon === null
        ? ''
        : h(OIcon, { icon: s.icon === 'check' ? Check : Lock, label: t(s.label) })
    }
    case 'amount':
      return filtered.value
        ? h(
            'span',
            { class: 'search-view__amounts' },
            r.account_amounts.map((m) => amountNode(m, r, 'always')),
          )
        : amountNode(r.amount, r, 'never')
  }
}

const SORTABLE_IDS: readonly SearchColumn[] = ['date', 'description', 'amount']
const columns = computed<OColumn<SearchResultRowDto>[]>(() =>
  searchColumns({ filtered: filtered.value, category: category.value }).map((c) => ({
    id: c,
    header: header(c),
    cell: (r) => cell(c, r),
    sortable: SORTABLE_IDS.includes(c),
    ...(c === 'date' ? { width: 'calc(var(--o-space-9) * 2)' } : {}),
    ...(c === 'status' ? { width: 'var(--o-space-9)' } : {}),
    ...(c === 'amount' ? { numeric: true, width: 'calc(var(--o-space-9) * 2)' } : {}),
    ...(c === 'description' ? { minWidth: 'calc(var(--o-space-9) * 4)' } : {}),
    ...(c === 'from' || c === 'to' || c === 'other'
      ? { minWidth: 'calc(var(--o-space-9) * 2)' }
      : {}),
  })),
)

const display = computed<(SearchResultRowDto | null)[]>(() =>
  pages.hasMore.value ? [...rows.value, null] : rows.value,
)
const sortState = computed(() => ({ column: url.value.sort, descending: url.value.dir === 'desc' }))
function onSort(column: string): void {
  if (column === 'date' || column === 'description' || column === 'amount')
    setUrl(nextSort(url.value, column))
}
function onRange(_start: number, end: number): void {
  if (end >= display.value.length - 1) pages.loadMore()
}

// --- Selection, opening and Back --------------------------------------------------------------

const table = ref<{ scrollToIndex: (i: number) => void } | null>(null)
const selected = ref<string | null>(null)
const selectedRow = computed(() => rows.value.find((r) => r.transaction === selected.value) ?? null)
const listUrl = computed(() => route.fullPath)

// Back restores the selection (UX-APP-SHELL 4.2), loading pages until its row is there.
watch(
  () => rows.value.length,
  async () => {
    const id = session.selectedIn(listUrl.value)
    if (id === null || selected.value !== null) return
    const i = rows.value.findIndex((r) => r.transaction === id)
    if (i < 0) {
      pages.loadMore()
      return
    }
    selected.value = id
    await nextTick()
    table.value?.scrollToIndex(i)
  },
  { immediate: true },
)

function onSelect(key: string): void {
  selected.value = key
}
function openRow(r: SearchResultRowDto, account: string = r.open_account): void {
  session.select(listUrl.value, r.transaction)
  void router.push(openPath(r, account))
}
function onActivate(r: SearchResultRowDto): void {
  openRow(r)
}

const otherMenu = ref<{ open: boolean; row: SearchResultRowDto | null; others: string[] }>({
  open: false,
  row: null,
  others: [],
})
const otherItems = computed<MenuItem[]>(() =>
  otherMenu.value.others.map((id) => {
    const a = byId.value.get(id)
    return {
      id: `other:${id}`,
      label: a ? fullName(a, byId.value) : id,
      run: () => {
        const r = otherMenu.value.row
        if (r) openRow(r, id)
      },
    }
  }),
)
function goToOther(r: SearchResultRowDto, others: string[]): void {
  if (others.length === 1) openRow(r, others[0])
  else otherMenu.value = { open: true, row: r, others }
}

const rowMenuItems = computed<MenuItem[]>(() => {
  const r = selectedRow.value
  if (r === null) return []
  const others = otherAccounts(r)
  return [
    {
      id: 'searchResult.open',
      label: t('command.search_result.open'),
      shortcut: 'Enter',
      run: () => {
        openRow(r)
      },
    },
    ...(others.length === 0
      ? []
      : [
          {
            id: 'searchResult.goToOther',
            label: t('command.search_result.go_to_other'),
            shortcut: 'J',
            run: () => {
              goToOther(r, others)
            },
          },
        ]),
    {
      id: 'searchResult.history',
      label: t('command.search_result.history'),
      run: () => {
        showHistory(r)
      },
    },
  ]
})
function showHistory(r: SearchResultRowDto): void {
  void router.push(`/history/transactions/${r.transaction}`)
}

// --- Commands --------------------------------------------------------------------------------

const criteriaPanel = ref<{ focusText: () => void } | null>(null)
function focusText(): void {
  criteriaPanel.value?.focusText()
}
const unregister = registry.register(
  searchViewCommands({
    selected: () => selectedRow.value,
    filterActive: () => filtersSet.value,
    clearFilters,
    closeMatches: () => url.value.close,
    toggleCloseMatches: () => {
      update({ close: !url.value.close })
    },
    focusText,
    // The grid opens its own row on Enter; buttons and links keep their Enter.
    canOpenFromFocus: () => {
      if (shell.paletteOpen) return true
      const el = document.activeElement
      if (el instanceof HTMLButtonElement || el instanceof HTMLAnchorElement) return false
      return el?.closest('[role="grid"]') == null && el?.closest('input, textarea') == null
    },
    open: (r) => {
      openRow(r)
    },
    goToOther,
    history: showHistory,
  }),
)
onBeforeUnmount(unregister)

// `/` focuses the text with its content selected (1.1).
function takeFocus(): void {
  if (!session.focusPending) return
  session.focusPending = false
  focusText()
}
onMounted(async () => {
  await nextTick()
  takeFocus()
})
watch(
  () => session.focusTick,
  () => {
    void nextTick(takeFocus)
  },
)

// --- States ----------------------------------------------------------------------------------

const count = computed(() => pages.total.value)
const countText = computed(() =>
  count.value === null ? '' : t('search.count', { count: count.value }, count.value),
)
// The count is announced politely when it changes (FEAT-SEARCH-AC20).
let announced: number | null = null
watch([count, pages.isFetching], ([n, fetching]) => {
  if (n === null || fetching || n === announced) return
  announced = n
  announce(countText.value)
})

const noMatches = computed(
  () => !pages.isPending.value && !pages.isError.value && count.value === 0,
)
const emptyBook = computed(() => noMatches.value && !hasText.value && !filtersSet.value)
const queryText = computed(() => session.text.trim())
const noMatchTitle = computed(() =>
  queryText.value === ''
    ? t('search.no_match.filters')
    : t('search.no_match.text', { text: queryText.value }),
)
const noMatchHint = computed(() => {
  const hint = t('search.no_match.hint')
  return hasText.value && !url.value.close ? `${hint} ${t('search.no_match.close_hint')}` : hint
})

const addTransaction = computed(() => registry.byId('transaction.new'))
</script>

<template>
  <section class="search-view">
    <ViewHeader :title="t('search.title')" />
    <SearchCriteria
      ref="criteriaPanel"
      :url="url"
      :accounts="accounts.data.value ?? []"
      :currency="defaultCurrency"
      :amount-error="amountError"
      :filters-set="filtersSet"
      :offline="!connection.online"
      @update="update"
      @clear="clearFilters"
    />
    <OPending v-if="showPending" />
    <OInlineMessage v-if="pages.isError.value" tone="danger">
      {{ t('search.error') }}
      <template #action>
        <OButton @click="pages.retry()">{{ t('shell.fatal.retry') }}</OButton>
      </template>
    </OInlineMessage>
    <OSkeleton v-if="pages.isPending.value" :rows="8" />
    <OEmptyState v-else-if="emptyBook" :title="t('search.empty_book')" text="">
      <template #actions>
        <OButton
          :disabled="!(addTransaction?.available() ?? false)"
          @click="void addTransaction?.run()"
          >{{ t('command.transaction.new') }}</OButton
        >
      </template>
    </OEmptyState>
    <OEmptyState v-else-if="noMatches" :title="noMatchTitle" :text="noMatchHint">
      <template #actions>
        <OButton v-if="filtersSet" @click="clearFilters">{{
          t('command.search.clear_filters')
        }}</OButton>
        <OButton v-if="hasText && !url.close" @click="update({ close: true })">{{
          t('search.close_matches')
        }}</OButton>
        <OButton v-if="!filtersSet && (!hasText || url.close)" @click="focusText">{{
          t('command.search.focus_text')
        }}</OButton>
      </template>
    </OEmptyState>
    <template v-else-if="rows.length > 0">
      <div class="search-view__strip">
        <SearchTotal
          :total="total.data.value"
          :account="chosen"
          :commodity="viewOf"
          :pending="showPending"
        />
        <span class="search-view__count">{{ countText }}</span>
      </div>
      <div class="search-view__table">
        <OMenu v-model:open="otherMenu.open" :items="otherItems" :label="t('register.other.label')">
          <template #trigger
            ><button
              type="button"
              class="search-view__other-anchor"
              tabindex="-1"
              :aria-label="t('register.other.label')"
          /></template>
        </OMenu>
        <OContextMenu :items="rowMenuItems" :disabled="rowMenuItems.length === 0">
          <OTable
            ref="table"
            :rows="display"
            :columns="columns"
            :row-key="(r: SearchResultRowDto) => r.transaction"
            :label="t('search.results')"
            :selected="selected"
            :muted="(r: SearchResultRowDto) => r.upcoming"
            :sort="sortState"
            @select="onSelect"
            @range="onRange"
            @activate="onActivate"
            @sort="onSort"
          />
        </OContextMenu>
      </div>
    </template>
  </section>
</template>

<style scoped>
.search-view {
  display: flex;
  flex-direction: column;
  min-block-size: 0;
  block-size: 100%;
}
.search-view__strip {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--o-space-4);
  padding-block: var(--o-space-2);
}
.search-view__count {
  color: var(--o-color-text-muted);
}
.search-view__table {
  flex: 1;
  min-block-size: 0;
  display: flex;
  flex-direction: column;
}
.search-view__other-anchor {
  position: absolute;
  inline-size: 0;
  block-size: 0;
  padding: 0;
  border: 0;
  opacity: 0;
}
:deep(.search-view__description) {
  display: flex;
  flex-direction: column;
  min-inline-size: 0;
}
:deep(.search-view__line) {
  display: inline-flex;
  align-items: center;
  gap: var(--o-space-2);
}
:deep(.search-view__note) {
  color: var(--o-color-text-muted);
  font-size: var(--o-text-sm);
}
:deep(.search-view__amount s) {
  color: var(--o-color-text-muted);
}
:deep(.search-view__amounts) {
  display: inline-flex;
  gap: var(--o-space-3);
}
</style>
