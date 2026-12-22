<script setup lang="ts">
import { Check, Ellipsis, TriangleAlert } from '@lucide/vue'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type {
  CommodityDto,
  DateText,
  PriceDto,
  PriceSetDto,
  PriceUpdateRowDto,
} from '@/api/generated/types'
import { localToday, queryKeys, useAllCommodities } from '@/api/queries'
import { useCommandRegistry } from '@/commands/registry'
import { showUndoToast } from '@/commands/undo'
import type { MenuItem } from '@/design-system/components/menu'
import KButton from '@/design-system/components/KButton.vue'
import KDateInput from '@/design-system/components/KDateInput.vue'
import KEmptyState from '@/design-system/components/KEmptyState.vue'
import KField from '@/design-system/components/KField.vue'
import KIcon from '@/design-system/components/KIcon.vue'
import KIconButton from '@/design-system/components/KIconButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KLink from '@/design-system/components/KLink.vue'
import KMenu from '@/design-system/components/KMenu.vue'
import { useToast } from '@/design-system/components/toast'
import KSkeleton from '@/design-system/components/KSkeleton.vue'
import { useFormat } from '@/i18n/context'
import { commodityView } from '@/i18n/format/commodity'
import { formatDate } from '@/i18n/format/date'
import { formatMoney, formatPrice } from '@/i18n/format/money'
import { announce } from '@/shell/announce'
import { useFailureReport } from '@/shell/session'
import ViewHeader from '@/shell/ViewHeader.vue'
import { useConnectionStore } from '@/stores/connection'
import { usePrefsStore } from '@/stores/prefs'
import { useShellStore } from '@/stores/shell'
import { EDITOR_PATH } from '../price-providers/editor'
import { pricesViewCommands } from './commands'
import { usePriceDialog } from './dialog'
import { showsRateHint } from './fetch-present'
import { createFetchRun, type RowState } from './fetch-run'
import FetchOutcomeCell from './FetchOutcomeCell.vue'
import OnlinePriceHost from './OnlinePriceHost.vue'
import { commodityTitle, priceText } from './present'
import PriceRowInput from './PriceRowInput.vue'
import { pricesKeys, useUpdateRows } from './queries'

/** Update prices (FEAT-PRICES 3): one row per held security or foreign currency. */
const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const client = useClient()
const ctx = useFormat()
const prefs = usePrefsStore()
const queryClient = useQueryClient()
const connection = useConnectionStore()
const dialog = usePriceDialog()
const shell = useShellStore()
const report = useFailureReport()
const commodities = useAllCommodities()

const date = ref<DateText>(localToday())
const future = computed(() => date.value > localToday())
/** Show all, for this visit only: a focused commodity that isn't held (3.7). */
const forceAll = ref(false)
const showAll = computed(() => prefs.prefs.showAllPrices || forceAll.value)

const pages = useUpdateRows(date, showAll)
const rows = computed(() => pages.data.value?.pages.flatMap((p) => p.rows) ?? [])
const hasPriceable = computed(() => pages.data.value?.pages[0]?.has_priceable ?? false)
const byId = computed(() => new Map((commodities.data.value ?? []).map((c) => [c.id, c])))

type Section = { key: string; heading: string; rows: PriceUpdateRowDto[] }
const sections = computed<Section[]>(() => {
  const out: Section[] = []
  for (const row of rows.value) {
    const key = row.held ? row.group : 'not_held'
    let last = out.at(-1)
    if (last?.key !== key) {
      const heading = {
        security: t('prices.group.securities'),
        currency: t('prices.group.currencies'),
        not_held: t('prices.group.not_held'),
      }[key]
      last = { key, heading, rows: [] }
      out.push(last)
    }
    last.rows.push(row)
  }
  return out
})

// What a save told us, per commodity: "Saved" and "Replaced …" (3.6). A new date starts over.
const saves = ref<Record<string, PriceSetDto>>({})
watch(date, () => {
  saves.value = {}
})
/**
 * The feedback a row shows: only while the saved price is the one its Last price uses. Undo
 * takes the price away (or, for a replaced one, brings back the old value and entry time under
 * the same id), and the row is back to its previous state (AC2, AC3).
 */
const feedback = computed<Record<string, { replaced: PriceDto | null }>>(() => {
  const out: Record<string, { replaced: PriceDto | null }> = {}
  for (const row of rows.value) {
    const saved = saves.value[row.commodity]
    if (!saved) continue
    const shown = (row.last?.used ?? []).some(
      (u) =>
        u.price.id === saved.price.id &&
        u.price.entered_at === saved.price.entered_at &&
        u.price.value === saved.price.value,
    )
    if (shown) out[row.commodity] = { replaced: saved.replaced }
  }
  return out
})

function commodityOf(id: string): CommodityDto | undefined {
  return byId.value.get(id)
}

async function onSaved(commodity: string, result: PriceSetDto): Promise<void> {
  saves.value = { ...saves.value, [commodity]: result }
  announce(t('prices.saved'))
  await Promise.all([
    queryClient.invalidateQueries({ queryKey: pricesKeys.all }),
    queryClient.invalidateQueries({ queryKey: ['sidebar'] }),
    queryClient.invalidateQueries({ queryKey: queryKeys.peekUndo }),
  ])
}

const root = ref<HTMLElement | null>(null)
/** The New price fields in row order, with their commodity. */
function inputs(): { commodity: string; el: HTMLInputElement }[] {
  return [...(root.value?.querySelectorAll<HTMLElement>('[data-price-input]') ?? [])].flatMap(
    (box) => {
      const el = box.querySelector('input')
      return el ? [{ commodity: box.dataset.commodity ?? '', el }] : []
    },
  )
}
function advance(from: string): void {
  const all = inputs()
  const i = all.findIndex((f) => f.commodity === from)
  all[i + 1]?.el.focus()
}

// ?focus=<commodity id> (3.7): turn Show all on for this visit if the row isn't held, load
// pages until the row exists, and focus its field.
const pendingFocus = ref<string | null>(null)
async function startFocus(id: string): Promise<void> {
  const position = await client.call('price_update_position', {
    date: date.value,
    show_all: true,
    commodity: id,
  })
  if (position === null) return
  if (!position.held && !prefs.prefs.showAllPrices) forceAll.value = true
  pendingFocus.value = id
}
watch(
  () => route.query.focus,
  (id) => {
    if (typeof id === 'string') void startFocus(id)
  },
  { immediate: true },
)
watch([rows, () => pages.hasNextPage.value], async () => {
  const id = pendingFocus.value
  if (id === null) return
  await nextTick()
  const el = inputs().find((f) => f.commodity === id)?.el
  if (el) {
    pendingFocus.value = null
    el.scrollIntoView({ block: 'center' })
    el.focus()
  } else if (pages.hasNextPage.value && !pages.isFetchingNextPage.value) {
    void pages.fetchNextPage()
  }
})

function toggleShowAll(): void {
  forceAll.value = false
  prefs.set('showAllPrices', !prefs.prefs.showAllPrices)
}
const menuItems = computed<MenuItem[]>(() => [
  {
    id: 'prices.showAll',
    label: showAll.value ? t('command.prices.show_held') : t('command.prices.show_all'),
    run: toggleShowAll,
  },
  {
    id: 'prices.add',
    label: t('command.prices.add'),
    disabled: connection.readOnly,
    run: () => {
      dialog.openAdd({ date: date.value })
    },
  },
])

// --- Fetch prices (FEAT-PRICE-PROVIDERS 4) ---
const states = ref<Record<string, RowState>>({})
const phase = ref<'idle' | 'running' | 'finished'>('idle')
const stopping = ref(false)
/** Read through a call: Stop is pressed while `startFetch` awaits, which TS can't see. */
const stopRequested = (): boolean => stopping.value
let current: ReturnType<typeof createFetchRun> | null = null
const fetchable = computed(() => rows.value.filter((r) => r.has_provider_reference))
/** Fetching gets today's prices only (4.1). */
const onToday = computed(() => date.value === localToday())
const canFetch = computed(() => onToday.value && !connection.readOnly)
const notTodayId = 'prices-fetch-not-today'

async function refresh(): Promise<void> {
  await Promise.all([
    queryClient.invalidateQueries({ queryKey: pricesKeys.all }),
    queryClient.invalidateQueries({ queryKey: ['sidebar'] }),
    queryClient.invalidateQueries({ queryKey: queryKeys.peekUndo }),
  ])
}

async function startFetch(): Promise<void> {
  if (phase.value === 'running' || !canFetch.value) return
  states.value = {}
  stopping.value = false
  phase.value = 'running'
  // Every listed row is fetched, whichever pages are shown (4.2): load the rest first.
  try {
    while (pages.hasNextPage.value && !stopRequested()) await pages.fetchNextPage()
  } catch (e) {
    phase.value = 'idle'
    report(KuduCashError.from(e))
    return
  }
  const list = fetchable.value
  // Stopped while the pages loaded: nothing was started, so nothing is fetched.
  if (unmounted || stopRequested() || list.length === 0) {
    phase.value = 'idle'
    return
  }
  announce(t('prices.fetch.started', { count: list.length }, list.length))
  const today = localToday()
  const run = createFetchRun({
    rows: list.map((r) => ({ commodityId: r.commodity, currencyId: r.currency })),
    date: today,
    parallel: 4,
    call: (row, runId) =>
      client.call(
        'fetch_price',
        { run_id: runId, commodity_id: row.commodityId, currency_id: row.currencyId, date: today },
        { background: true },
      ),
    cancel: async (runId) => {
      await client.call('cancel_price_run', { run_id: runId }, { background: true })
    },
    save: (results) => client.call('save_fetched_prices', { results }),
    onChange: (id, state) => {
      const { [id]: _gone, ...rest } = states.value
      states.value = state === null ? rest : { ...rest, [id]: state }
    },
  })
  current = run
  try {
    const summary = await run.start()
    if (current !== run) return
    await refresh()
    phase.value = 'finished'
    const text =
      summary.fetched === 0
        ? t('prices.fetch.toast_none')
        : [
            t('prices.fetch.toast_fetched', { count: summary.fetched }, summary.fetched),
            ...(summary.failed > 0
              ? [t('prices.fetch.toast_failed', { count: summary.failed }, summary.failed)]
              : []),
          ].join(' ')
    announce(text)
    if (summary.fetched === 0) useToast().show({ text, tone: 'warning' })
    else showUndoToast(text)
  } catch (e) {
    if (current === run) phase.value = 'idle'
    report(KuduCashError.from(e))
  } finally {
    if (current === run) current = null
    if (phase.value === 'running') phase.value = 'idle'
  }
}
function stopFetch(): void {
  stopping.value = true
  current?.stop()
}
// Stop stays focusable while the run stops (it is pending, not disabled); when the run ends
// and Fetch prices takes its place, the focus moves there instead of to the page.
watch(
  phase,
  async (now, before) => {
    if (before !== 'running' || now === 'running') return
    if (!document.activeElement?.matches('[data-fetch-stop]')) return
    await nextTick()
    root.value?.querySelector<HTMLElement>('[data-fetch-start]')?.focus()
  },
  { flush: 'pre' },
)
/** Leaving the view or locking the book: running calls are cancelled, nothing is saved (4.5). */
function abandonFetch(): void {
  const run = current
  current = null
  run?.abandon()
}
let unmounted = false
onBeforeUnmount(() => {
  unmounted = true
  abandonFetch()
})
watch(
  () => shell.state.kind,
  (kind) => {
    if (kind !== 'open') abandonFetch()
  },
)

// ?fetch=1 (the palette command): today's date, then fetch once the rows are there (5.3).
const pendingFetch = ref(false)
watch(
  () => route.query.fetch,
  (v) => {
    if (v === undefined) return
    date.value = localToday()
    pendingFetch.value = true
    const { fetch: _fetch, ...rest } = route.query
    void router.replace({ query: rest })
  },
  { immediate: true },
)
watch([pendingFetch, () => pages.isFetching.value, () => pages.isPending.value], () => {
  if (!pendingFetch.value || pages.isPending.value || pages.isFetching.value) return
  if (date.value !== localToday()) return
  pendingFetch.value = false
  void startFetch()
})

// Row actions of the Online column (4.6, 5.2). The cell's links are out of the tab order, so
// the same actions are commands on the row whose field had the focus last.
const lastRow = ref<string | null>(null)
function onFocusin(e: FocusEvent): void {
  const id = (e.target as HTMLElement | null)?.closest<HTMLElement>('tr[data-commodity]')?.dataset
    .commodity
  if (id !== undefined) lastRow.value = id
}
function providerPathOf(id: string | null): string | null {
  const c = id === null ? undefined : commodityOf(id)
  return c?.price_provider ? `${EDITOR_PATH}/${c.price_provider}` : null
}
const editing = ref<CommodityDto | null>(null)
function editOnlinePrice(id: string): void {
  const c = commodityOf(id)
  if (c) editing.value = c
}
function rowMenu(row: PriceUpdateRowDto): MenuItem[] {
  const path = providerPathOf(row.commodity)
  return [
    {
      id: 'prices.openProvider',
      label: t('prices.fetch.open_provider'),
      disabled: path === null,
      run: () => void router.push(path ?? EDITOR_PATH),
    },
    {
      id: 'commodity.editOnlinePrice',
      label: t('command.commodity.edit_online_price'),
      disabled: connection.readOnly,
      run: () => {
        editOnlinePrice(row.commodity)
      },
    },
  ]
}
const rowCommand = (run: (id: string) => void, ok: (id: string) => boolean) => () => {
  const id = lastRow.value
  const present = id !== null && rows.value.some((r) => r.commodity === id)
  return {
    available: present && ok(id),
    run: () => {
      if (id !== null) run(id)
    },
  }
}
const unregister = useCommandRegistry().register(
  pricesViewCommands({
    showAll: () => showAll.value,
    toggle: toggleShowAll,
    openProvider: rowCommand(
      (id) => void router.push(providerPathOf(id) ?? EDITOR_PATH),
      (id) => providerPathOf(id) !== null,
    ),
    editOnlinePrice: rowCommand(editOnlinePrice, () => !connection.readOnly),
  }),
)
onBeforeUnmount(unregister)

const expert = computed(() => prefs.prefs.expert)
function quantityText(row: PriceUpdateRowDto, c: CommodityDto): string {
  return formatMoney(row.quantity, commodityView(c), ctx.value, { expert: expert.value })
}
function lastPriceText(row: PriceUpdateRowDto, c: CommodityDto, cur: CommodityDto): string {
  return row.last ? priceText({ commodity: c, currency: cur, value: row.last.rate }, ctx.value) : ''
}
function throughText(row: PriceUpdateRowDto): string | undefined {
  const used = row.last?.used ?? []
  if (used.length < 2) return undefined
  const text = (u: (typeof used)[number]) => {
    const a = commodityOf(u.price.commodity)
    const b = commodityOf(u.price.currency)
    return a && b ? priceText({ commodity: a, currency: b, value: u.price.value }, ctx.value) : ''
  }
  const [first, second] = used
  return first && second
    ? t('prices.through', { first: text(first), second: text(second) })
    : undefined
}
/** The Online column is there while any row has a provider reference (4.1). */
const showOnline = computed(() => fetchable.value.length > 0)
/** The "no rate" hint needs the refreshed row, so it waits for the end of the run (4.6). */
function noRate(row: PriceUpdateRowDto): boolean {
  const state = states.value[row.commodity]
  const cur = commodityOf(row.currency)
  return (
    phase.value === 'finished' &&
    state?.kind === 'done' &&
    cur !== undefined &&
    showsRateHint(state.outcome, cur.symbol, row.last)
  )
}
function replacedText(p: PriceDto, cur: CommodityDto): string {
  return t('prices.replaced', { price: formatPrice(p.value, commodityView(cur), ctx.value) })
}
</script>

<template>
  <section ref="root" class="prices-view" @focusin="onFocusin">
    <ViewHeader :title="t('prices.title')">
      <template #primary>
        <KButton
          v-if="phase === 'running'"
          data-fetch-stop
          :pending="stopping"
          @click="stopFetch"
          >{{ t('prices.fetch.stop') }}</KButton
        >
        <KButton
          v-else-if="fetchable.length > 0 || pages.hasNextPage.value"
          data-fetch-start
          variant="primary"
          :disabled="!canFetch"
          :aria-describedby="onToday ? undefined : notTodayId"
          @click="startFetch"
          >{{ t('prices.fetch.action') }}</KButton
        >
      </template>
      <template #menu>
        <KMenu :items="menuItems" :label="t('prices.menu.more')">
          <template #trigger>
            <KIconButton :label="t('prices.menu.more')" :icon="Ellipsis" />
          </template>
        </KMenu>
      </template>
    </ViewHeader>

    <div class="prices-view__date">
      <KField :label="t('prices.prices_on')" :error="future ? t('prices.future') : ''">
        <KDateInput
          :model-value="date"
          :label="t('prices.prices_on')"
          @update:model-value="(d) => d !== null && (date = d)"
        />
      </KField>
      <p v-if="fetchable.length > 0 && !onToday" :id="notTodayId" class="prices-view__muted">
        {{ t('prices.fetch.not_today') }}
      </p>
    </div>

    <KInlineMessage v-if="pages.isError.value" tone="danger">
      {{ t('prices.load_error') }}
      <template #action>
        <KButton @click="pages.refetch()">{{ t('shell.fatal.retry') }}</KButton>
      </template>
    </KInlineMessage>
    <KSkeleton v-else-if="pages.isPending.value" :rows="6" />
    <KEmptyState
      v-else-if="rows.length === 0"
      :title="hasPriceable ? t('prices.empty.held') : t('prices.empty.none')"
      text=""
    >
      <template #actions>
        <KButton v-if="hasPriceable && !showAll" @click="toggleShowAll">{{
          t('command.prices.show_all')
        }}</KButton>
        <KButton :disabled="connection.readOnly" @click="dialog.openAdd({ date })">{{
          t('command.prices.add')
        }}</KButton>
      </template>
    </KEmptyState>
    <div v-else class="prices-view__scroll">
      <table class="prices-view__table" :class="{ 'prices-view__table--online': showOnline }">
        <colgroup>
          <col />
          <col class="prices-view__col-held" />
          <col class="prices-view__col-last" />
          <col class="prices-view__col-new" />
          <col class="prices-view__col-value" />
          <col v-if="showOnline" class="prices-view__col-online" />
          <col v-if="showOnline" class="prices-view__col-actions" />
        </colgroup>
        <thead>
          <tr>
            <th scope="col">{{ t('prices.columns.name') }}</th>
            <th scope="col" class="prices-view__num">{{ t('prices.columns.held') }}</th>
            <th scope="col">{{ t('prices.columns.last_price') }}</th>
            <th scope="col">{{ t('prices.columns.new_price') }}</th>
            <th scope="col" class="prices-view__num">{{ t('prices.columns.value') }}</th>
            <th v-if="showOnline" scope="col">{{ t('prices.fetch.column') }}</th>
            <th v-if="showOnline" scope="col">
              <span class="k-visually-hidden">{{ t('prices.fetch.row_actions_column') }}</span>
            </th>
          </tr>
        </thead>
        <tbody v-for="section in sections" :key="section.key">
          <tr class="prices-view__group">
            <th scope="colgroup" :colspan="showOnline ? 7 : 5">{{ section.heading }}</th>
          </tr>
          <template v-for="row in section.rows" :key="row.commodity">
            <tr
              v-if="commodityOf(row.commodity) && commodityOf(row.currency)"
              :data-commodity="row.commodity"
            >
              <td>
                <KLink :to="`/prices/${row.commodity}`">{{
                  commodityTitle(commodityOf(row.commodity) as CommodityDto, expert)
                }}</KLink>
              </td>
              <td class="prices-view__num">
                {{ quantityText(row, commodityOf(row.commodity) as CommodityDto) }}
              </td>
              <td>
                <div v-if="row.last" class="prices-view__last" :title="throughText(row)">
                  <span>{{
                    lastPriceText(
                      row,
                      commodityOf(row.commodity) as CommodityDto,
                      commodityOf(row.currency) as CommodityDto,
                    )
                  }}</span>
                  <KIcon
                    v-if="row.last.stale"
                    :icon="TriangleAlert"
                    :label="t('prices.old_icon')"
                  />
                  <KIcon v-if="feedback[row.commodity]" :icon="Check" :label="t('prices.saved')" />
                </div>
                <div v-else class="prices-view__last">
                  <KIcon :icon="TriangleAlert" />
                  <span>{{ t('prices.no_price_yet') }}</span>
                </div>
                <small v-if="row.last" class="prices-view__muted">
                  {{ formatDate(row.last.date, ctx, 'medium') }}
                  <template v-if="row.last.stale && row.last.age_days !== null">
                    ·
                    {{ t('prices.days_old', { count: row.last.age_days }, row.last.age_days) }}
                  </template>
                </small>
                <small v-if="feedback[row.commodity]?.replaced" class="prices-view__muted">
                  {{
                    replacedText(
                      feedback[row.commodity]?.replaced as PriceDto,
                      commodityOf(row.currency) as CommodityDto,
                    )
                  }}
                </small>
              </td>
              <td class="prices-view__input">
                <PriceRowInput
                  :commodity="commodityOf(row.commodity) as CommodityDto"
                  :currency="commodityOf(row.currency) as CommodityDto"
                  :date="date"
                  :blocked="future"
                  @saved="(r) => onSaved(row.commodity, r)"
                  @advance="advance(row.commodity)"
                />
              </td>
              <td class="prices-view__num">
                {{
                  row.value
                    ? formatMoney(
                        row.value.amount,
                        commodityView(
                          commodityOf(row.value.commodity) ??
                            (commodityOf(row.currency) as CommodityDto),
                        ),
                        ctx,
                      )
                    : '—'
                }}
              </td>
              <td v-if="showOnline" class="prices-view__online">
                <FetchOutcomeCell
                  v-if="row.has_provider_reference"
                  :state="states[row.commodity]"
                  :symbol="(commodityOf(row.commodity) as CommodityDto).symbol"
                  :row-currency="(commodityOf(row.currency) as CommodityDto).symbol"
                  :no-rate="noRate(row)"
                  :provider-path="providerPathOf(row.commodity)"
                  :commodity-path="`/prices/${row.commodity}`"
                />
              </td>
              <td v-if="showOnline" class="prices-view__actions">
                <KMenu
                  :items="rowMenu(row)"
                  :label="
                    t('prices.fetch.row_actions', {
                      symbol: (commodityOf(row.commodity) as CommodityDto).symbol,
                    })
                  "
                >
                  <template #trigger>
                    <KIconButton
                      tabindex="-1"
                      :label="
                        t('prices.fetch.row_actions', {
                          symbol: (commodityOf(row.commodity) as CommodityDto).symbol,
                        })
                      "
                      :icon="Ellipsis"
                    />
                  </template>
                </KMenu>
              </td>
            </tr>
          </template>
        </tbody>
      </table>
    </div>
    <OnlinePriceHost v-if="editing" :commodity="editing" @close="editing = null" />
    <div v-if="rows.length > 0 && pages.hasNextPage.value" class="prices-view__more">
      <KButton variant="ghost" @click="pages.fetchNextPage()">{{ t('prices.load_more') }}</KButton>
    </div>
  </section>
</template>

<style scoped>
.prices-view {
  display: flex;
  flex-direction: column;
  min-block-size: 0;
  block-size: 100%;
}
.prices-view__date {
  padding-block-end: var(--k-space-5);
  max-inline-size: calc(var(--k-space-9) * 3);
}
/* The table looks like an KTable (UX-DESIGN-SYSTEM 11). It stays a plain table because its
   rows hold fields, which KTable's grid keyboard navigation would take the arrow keys from. */
.prices-view__scroll {
  min-block-size: 0;
  overflow: auto;
  border: 1px solid var(--k-color-border-subtle);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface);
}
.prices-view__table {
  inline-size: 100%;
  /* Fixed columns; when they don't fit, the table scrolls sideways (NFR-I18N-AC16). The name
     column takes the rest, at least 160 px wide. */
  min-inline-size: calc(var(--k-space-9) * 13.5);
  table-layout: fixed;
  border-collapse: collapse;
  font-size: var(--k-text-body);
  line-height: var(--k-text-body-lh);
}
/* The Online column and the row actions come on top, not out of the name's room. */
.prices-view__table--online {
  min-inline-size: calc(var(--k-space-9) * 17.25);
}
.prices-view__col-held {
  inline-size: calc(var(--k-space-9) * 2.5);
}
.prices-view__col-last {
  inline-size: calc(var(--k-space-9) * 3.5);
}
.prices-view__col-new {
  inline-size: calc(var(--k-space-9) * 3);
}
.prices-view__col-value {
  inline-size: calc(var(--k-space-9) * 2);
}
.prices-view__col-online {
  inline-size: calc(var(--k-space-9) * 3);
}
.prices-view__col-actions {
  inline-size: calc(var(--k-space-9) * 0.75);
}
.prices-view__table th,
.prices-view__table td {
  block-size: var(--k-row-height);
  padding: var(--k-space-3) var(--k-cell-padding-x);
  text-align: start;
  vertical-align: top;
  border-block-end: 1px solid var(--k-color-border-subtle);
}
.prices-view__table thead th {
  position: sticky;
  inset-block-start: 0;
  z-index: var(--k-layer-sticky);
  padding-block: 0;
  vertical-align: middle;
  font-weight: var(--k-weight-semibold);
  color: var(--k-color-text-muted);
  white-space: nowrap;
  background: var(--k-color-surface-sunken);
}
.prices-view__table tbody tr:not(.prices-view__group):hover {
  background: var(--k-color-surface-hover);
}
.prices-view__table tbody:last-child tr:last-child > * {
  border-block-end: 0;
}
/* Text cells line up with the text inside the New price field, which is a control high. */
.prices-view__table td {
  padding-block-start: calc(
    (var(--k-control-height) - var(--k-text-body-lh)) / 2 + var(--k-space-3)
  );
}
.prices-view__table td.prices-view__input {
  padding-block: var(--k-space-3);
}
/* Held is right-aligned and Last price left-aligned: a wider gap keeps their figures apart. */
.prices-view__table tr > :nth-child(3) {
  padding-inline-start: var(--k-space-6);
}
.prices-view__num {
  text-align: end !important;
  font-variant-numeric: var(--k-font-numeric);
  white-space: nowrap;
}
.prices-view__group th {
  block-size: auto;
  padding-block: var(--k-space-2);
  vertical-align: middle;
  color: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
  line-height: var(--k-text-sm-lh);
  font-weight: var(--k-weight-semibold);
  background: var(--k-color-surface-sunken);
}
.prices-view__last {
  display: flex;
  white-space: nowrap;
  align-items: center;
  gap: var(--k-space-2);
  font-variant-numeric: var(--k-font-numeric);
}
.prices-view__muted {
  display: block;
  color: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
  line-height: var(--k-text-sm-lh);
}
.prices-view__more {
  display: flex;
  justify-content: center;
  padding-block-start: var(--k-space-3);
}
</style>
