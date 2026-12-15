<script setup lang="ts">
import { Check, Ellipsis, TriangleAlert } from '@lucide/vue'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import { useClient } from '@/api'
import type {
  CommodityDto,
  DateText,
  PriceDto,
  PriceSetDto,
  PriceUpdateRowDto,
} from '@/api/generated/types'
import { localToday, queryKeys, useAllCommodities } from '@/api/queries'
import { useCommandRegistry } from '@/commands/registry'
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
import KSkeleton from '@/design-system/components/KSkeleton.vue'
import { useFormat } from '@/i18n/context'
import { commodityView } from '@/i18n/format/commodity'
import { formatDate } from '@/i18n/format/date'
import { formatMoney, formatPrice } from '@/i18n/format/money'
import { announce } from '@/shell/announce'
import ViewHeader from '@/shell/ViewHeader.vue'
import { useConnectionStore } from '@/stores/connection'
import { usePrefsStore } from '@/stores/prefs'
import { pricesViewCommands } from './commands'
import { usePriceDialog } from './dialog'
import { commodityTitle, priceText } from './present'
import PriceRowInput from './PriceRowInput.vue'
import { pricesKeys, useUpdateRows } from './queries'

/** Update prices (FEAT-PRICES 3): one row per held security or foreign currency. */
const { t } = useI18n()
const route = useRoute()
const client = useClient()
const ctx = useFormat()
const prefs = usePrefsStore()
const queryClient = useQueryClient()
const connection = useConnectionStore()
const dialog = usePriceDialog()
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
const unregister = useCommandRegistry().register(
  pricesViewCommands({ showAll: () => showAll.value, toggle: toggleShowAll }),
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
function replacedText(p: PriceDto, cur: CommodityDto): string {
  return t('prices.replaced', { price: formatPrice(p.value, commodityView(cur), ctx.value) })
}
</script>

<template>
  <section ref="root" class="prices-view">
    <ViewHeader :title="t('prices.title')">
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
      <table class="prices-view__table">
        <colgroup>
          <col />
          <col class="prices-view__col-held" />
          <col class="prices-view__col-last" />
          <col class="prices-view__col-new" />
          <col class="prices-view__col-value" />
        </colgroup>
        <thead>
          <tr>
            <th scope="col">{{ t('prices.columns.name') }}</th>
            <th scope="col" class="prices-view__num">{{ t('prices.columns.held') }}</th>
            <th scope="col">{{ t('prices.columns.last_price') }}</th>
            <th scope="col">{{ t('prices.columns.new_price') }}</th>
            <th scope="col" class="prices-view__num">{{ t('prices.columns.value') }}</th>
          </tr>
        </thead>
        <tbody v-for="section in sections" :key="section.key">
          <tr class="prices-view__group">
            <th scope="colgroup" colspan="5">{{ section.heading }}</th>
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
            </tr>
          </template>
        </tbody>
      </table>
    </div>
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
