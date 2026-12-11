<script setup lang="ts">
import {
  Command as CommandIcon,
  BarChart3,
  LayoutDashboard,
  Receipt,
  Search,
  Settings,
  Wallet,
} from '@lucide/vue'
import {
  ComboboxContent,
  ComboboxGroup,
  ComboboxInput,
  ComboboxItem,
  ComboboxLabel,
  ComboboxRoot,
  DialogContent,
  DialogOverlay,
  DialogPortal,
  DialogRoot,
  DialogTitle,
} from 'reka-ui'
import { computed, nextTick, ref, watch, type Component } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import type { SearchResultRowDto } from '@/api/generated/types'
import { useAllAccounts, useAllCommodities } from '@/api/queries'
import OBadge from '@/design-system/components/OBadge.vue'
import OIcon from '@/design-system/components/OIcon.vue'
import OKbd from '@/design-system/components/OKbd.vue'
import { useFormat } from '@/i18n/context'
import { commodityView, type CommodityView } from '@/i18n/format/commodity'
import { formatMoney } from '@/i18n/format/money'
import { usePlatform } from '@/platform/platform'
import ODate from '@/design-system/components/ODate.vue'
import ResultText from '@/features/search/ResultText.vue'
import { useTransactionsGroup } from '@/features/search/palette'
import { openPath, sideCell, sideNames } from '@/features/search/present'
import { DEFAULT_SEARCH_URL } from '@/features/search/url'
import { useSearchSession } from '@/features/search/session'
import { usePrefsStore } from '@/stores/prefs'
import { useShellStore } from '@/stores/shell'
import { shortcutText, useCommandRegistry } from '../registry'
import { rank, type Candidate } from './match'
import { useRecent } from './recent'

/** The command palette (UX-APP-SHELL 6). */
const props = defineProps<{ view: string | null }>()
const { t } = useI18n()
const shell = useShellStore()
const registry = useCommandRegistry()
const platform = usePlatform()
const router = useRouter()
const accounts = useAllAccounts()
const bookId = computed(() => (shell.state.kind === 'open' ? shell.state.book.book_id : null))
const recent = useRecent(bookId)

type Kind = 'command' | 'goto' | 'transaction' | 'searchAll'
interface Item extends Candidate {
  kind: Kind
  icon: Component
  shortcut: string | null
  hidden: boolean
  /** Commands of the current view are listed in their own group. */
  inView: boolean
  /** A transaction of the Transactions group. */
  row?: SearchResultRowDto
  run: () => void | Promise<void>
}

const commands = computed<Item[]>(() =>
  registry
    .inContext(props.view)
    // Unavailable commands aren't listed (6.4).
    .filter((c) => c.available())
    .map((c) => ({
      id: `command:${c.id}`,
      label: t(c.label, c.labelParams?.() ?? {}),
      synonyms: (c.synonyms ?? []).map((s) => t(s)),
      kind: 'command' as const,
      icon: c.icon ?? CommandIcon,
      shortcut: shortcutText(c.shortcut, platform),
      hidden: false,
      inView: c.context.startsWith('view:'),
      run: () => c.run(),
    })),
)

const accountItems = computed<Item[]>(() => {
  const list = accounts.data.value ?? []
  const byId = new Map(list.map((a) => [a.id, a]))
  return list.map((a) => {
    const names: string[] = [a.name]
    for (let p = a.parent; p !== null;) {
      const parent = byId.get(p)
      if (!parent) break
      names.unshift(parent.name)
      p = parent.parent
    }
    return {
      id: `account:${a.id}`,
      label: a.name,
      path: names.join(' › '),
      kind: 'goto' as const,
      icon: Wallet,
      shortcut: null,
      // Hidden accounts are found too, and marked (6.3).
      hidden: a.hidden,
      inView: false,
      run: () => void router.push(`/accounts/${a.id}`),
    }
  })
})

// Main areas and settings sections; Import joins with its spec.
const places = computed<Item[]>(() => [
  {
    id: 'area:overview',
    label: t('shell.area.overview'),
    kind: 'goto',
    icon: LayoutDashboard,
    shortcut: null,
    hidden: false,
    inView: false,
    run: () => void router.push('/overview'),
  },
  {
    id: 'area:reports',
    label: t('shell.area.reports'),
    kind: 'goto',
    icon: BarChart3,
    shortcut: null,
    hidden: false,
    inView: false,
    run: () => void router.push('/reports'),
  },
  {
    id: 'area:settings',
    label: t('shell.settings'),
    kind: 'goto',
    icon: Settings,
    shortcut: null,
    hidden: false,
    inView: false,
    run: () => void router.push('/settings'),
  },
])

const query = ref('')
watch(
  () => shell.paletteOpen,
  (open) => {
    if (open) query.value = shell.paletteQuery
  },
  { immediate: true },
)

interface Group {
  key: string
  label: string
  items: Item[]
}
const parsed = computed(() => {
  const q = query.value
  const prefix = ['>', '@', '#'].includes(q.charAt(0)) ? q.charAt(0) : null
  return { prefix, text: (prefix ? q.slice(1) : q).trim() }
})

// --- The Transactions group (FEAT-SEARCH 7) ---
const ctx = useFormat()
const prefs = usePrefsStore()
const searchSession = useSearchSession()
const commodities = useAllCommodities()
const UNKNOWN: CommodityView = { kind: 'currency', code: 'XXX', scale: 2 }
const viewOf = (id: string): CommodityView => {
  const c = (commodities.data.value ?? []).find((x) => x.id === id)
  return c ? commodityView(c) : UNKNOWN
}
const tx = useTransactionsGroup(
  computed(() => parsed.value.text),
  computed(() => parsed.value.prefix),
)
const accountById = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
const side = (ids: readonly string[]) =>
  sideCell(sideNames(ids, accountById.value, prefs.prefs.expert), t).text
const transactionItems = computed<Item[]>(() => {
  if (!tx.wanted.value) return []
  const items: Item[] = tx.rows.value.map((row) => ({
    id: `transaction:${row.transaction}`,
    label: row.description.map((s) => s.text).join(''),
    kind: 'transaction' as const,
    icon: Receipt,
    shortcut: null,
    hidden: false,
    inView: false,
    row,
    run: () => void router.push(openPath(row)),
  }))
  items.push({
    id: 'search:all',
    label: t('palette.search_all', { query: tx.text.value }),
    kind: 'searchAll',
    icon: Search,
    shortcut: null,
    hidden: false,
    inView: false,
    // Close matches are never part of the palette (AC25): open search with its defaults.
    run: () => void searchSession.open(tx.text.value, { ...DEFAULT_SEARCH_URL }),
  })
  return items
})
const groups = computed<Group[]>(() => {
  const { prefix, text } = parsed.value
  if (prefix === '#') {
    return transactionItems.value.length > 0
      ? [
          {
            key: 'transactions',
            label: t('palette.group.transactions'),
            items: transactionItems.value,
          },
        ]
      : []
  }
  if (text === '' && prefix === null) {
    const all = new Map(
      [...commands.value, ...accountItems.value, ...places.value].map((i) => [i.id, i]),
    )
    return [
      {
        key: 'recent',
        label: t('palette.group.recent'),
        items: recent.items.value.flatMap((id) => all.get(id) ?? []),
      },
      {
        key: 'view',
        label: t('palette.group.view'),
        items: commands.value.filter((c) => c.inView),
      },
      {
        key: 'commands',
        label: t('palette.group.commands'),
        items: commands.value.filter((c) => !c.inView),
      },
    ].filter((g) => g.items.length > 0)
  }
  const out: Group[] = []
  if (prefix !== '@') {
    const found = text === '' ? commands.value : rank(text, commands.value)
    out.push({ key: 'commands', label: t('palette.group.commands'), items: found })
  }
  if (prefix !== '>') {
    const pool = prefix === '@' ? accountItems.value : [...places.value, ...accountItems.value]
    out.push({
      key: 'goto',
      label: t('palette.group.goto'),
      items: text === '' ? pool.slice(0, 50) : rank(text, pool),
    })
  }
  if (transactionItems.value.length > 0) {
    out.push({
      key: 'transactions',
      label: t('palette.group.transactions'),
      items: transactionItems.value,
    })
  }
  return out.filter((g) => g.items.length > 0)
})
const itemsByValue = computed(
  () =>
    new Map<string, Item>(
      groups.value.flatMap((g) => g.items.map((i): [string, Item] => [`${g.key}|${i.id}`, i])),
    ),
)
const empty = computed(
  () => parsed.value.prefix !== '#' && groups.value.length === 0 && query.value.trim() !== '',
)

function choose(value: unknown) {
  const item = typeof value === 'string' ? itemsByValue.value.get(value) : undefined
  if (!item) return
  recent.push(item.id)
  shell.paletteOpen = false
  // Run after the dialog has closed, so focus moves on from where the palette returned it.
  void nextTick(() => item.run())
}
function onOpenChange(open: boolean) {
  // Esc in the combobox closes the whole palette.
  if (!open) shell.paletteOpen = false
}
</script>

<template>
  <DialogRoot v-model:open="shell.paletteOpen">
    <DialogPortal>
      <DialogOverlay class="palette__scrim" />
      <DialogContent class="palette" :aria-describedby="undefined">
        <DialogTitle class="o-visually-hidden">{{ t('palette.title') }}</DialogTitle>
        <ComboboxRoot
          :open="true"
          ignore-filter
          :model-value="null"
          @update:model-value="choose"
          @update:open="onOpenChange"
        >
          <ComboboxInput
            v-model="query"
            class="palette__input"
            :aria-label="t('palette.label')"
            :placeholder="t('palette.placeholder')"
            auto-focus
          />
          <ComboboxContent class="palette__content">
            <div data-viewport class="palette__viewport">
              <p v-if="query === ''" class="palette__hint">{{ t('palette.hint.prefixes') }}</p>
              <p v-if="empty" class="palette__note">
                {{ t('palette.empty', { query: parsed.text }) }}
              </p>
              <ComboboxGroup
                v-for="g in groups"
                :key="g.key"
                class="palette__group"
                :data-group="g.key"
              >
                <ComboboxLabel class="palette__group-label">{{ g.label }}</ComboboxLabel>
                <ComboboxItem
                  v-for="item in g.items"
                  :key="`${g.key}|${item.id}`"
                  :value="`${g.key}|${item.id}`"
                  :data-palette-id="item.id"
                  class="palette__item"
                >
                  <OIcon :icon="item.icon" size="sm" />
                  <template v-if="item.row">
                    <span class="palette__label palette__label--grow"
                      ><ResultText :segments="item.row.description"
                    /></span>
                    <ODate :value="item.row.post_date" />
                    <span class="palette__amount">{{
                      formatMoney(item.row.amount.amount, viewOf(item.row.amount.commodity), ctx)
                    }}</span>
                    <span class="palette__path palette__path--sides"
                      >{{ side(item.row.from) }} → {{ side(item.row.to) }}</span
                    >
                  </template>
                  <span v-else class="palette__label">{{ item.label }}</span>
                  <span v-if="item.path && item.path !== item.label" class="palette__path">{{
                    item.path
                  }}</span>
                  <OBadge v-if="item.hidden">{{ t('palette.hidden') }}</OBadge>
                  <OKbd v-if="item.shortcut" :shortcut="item.shortcut" />
                </ComboboxItem>
              </ComboboxGroup>
            </div>
          </ComboboxContent>
        </ComboboxRoot>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>

<style scoped>
.palette__scrim {
  position: fixed;
  inset: 0;
  z-index: var(--o-layer-dialog);
  background: var(--o-color-scrim);
  animation: o-fade-in var(--o-duration-fast) linear;
}
.palette {
  position: fixed;
  inset-block-start: var(--o-space-9);
  inset-inline: 0;
  z-index: var(--o-layer-dialog);
  display: flex;
  flex-direction: column;
  box-sizing: border-box;
  inline-size: min(calc(var(--o-space-9) * 10), calc(100% - var(--o-space-5) * 2));
  max-block-size: calc(100% - var(--o-space-9) * 2);
  margin-inline: auto;
  border: 1px solid var(--o-color-border);
  border-radius: var(--o-radius-lg);
  background: var(--o-color-surface-raised);
  box-shadow: var(--o-shadow-dialog);
  overflow: hidden;
  animation: o-fade-in var(--o-duration-fast) linear;
}
.palette__input {
  box-sizing: border-box;
  inline-size: 100%;
  min-block-size: calc(var(--o-control-height) + var(--o-space-3));
  padding-inline: var(--o-space-5);
  border: 0;
  border-block-end: 1px solid var(--o-color-border-subtle);
  background: transparent;
  color: var(--o-color-text);
  font: inherit;
  font-size: var(--o-text-md);
}
.palette__input:focus-visible {
  outline: var(--o-focus-ring);
  outline-offset: calc(var(--o-focus-ring-offset) * -1);
}
.palette__content {
  min-block-size: 0;
  overflow: auto;
}
.palette__viewport {
  /* Plain element: ComboboxViewport injects an inline <style> the CSP blocks. */
  padding: var(--o-space-2);
}
.palette__hint,
.palette__note {
  margin: 0;
  padding: var(--o-space-3);
  color: var(--o-color-text-muted);
  font-size: var(--o-text-sm);
}
.palette__group-label {
  padding: var(--o-space-3) var(--o-space-3) var(--o-space-1);
  color: var(--o-color-text-muted);
  font-size: var(--o-text-xs);
  font-weight: var(--o-weight-semibold);
}
.palette__item {
  display: flex;
  align-items: center;
  gap: var(--o-space-3);
  min-block-size: var(--o-row-height);
  padding-inline: var(--o-space-3);
  border-radius: var(--o-radius-sm);
  color: var(--o-color-text);
  font-size: var(--o-text-sm);
  cursor: pointer;
}
.palette__item[data-highlighted] {
  background: var(--o-color-surface-selected);
}
.palette__label {
  flex: none;
}
.palette__label--grow {
  flex: 1;
  min-inline-size: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.palette__amount {
  font-variant-numeric: var(--o-font-numeric);
  white-space: nowrap;
}
.palette__path--sides {
  flex: none;
  max-inline-size: calc(var(--o-space-9) * 4);
}
.palette__path {
  flex: 1;
  min-inline-size: 0;
  overflow: hidden;
  color: var(--o-color-text-muted);
  text-overflow: ellipsis;
  white-space: nowrap;
}
@media (forced-colors: active) {
  .palette__item[data-highlighted] {
    outline: 1px solid Highlight;
  }
}
</style>
