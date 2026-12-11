<script setup lang="ts">
import { Check, ChevronDown, ChevronRight, Ellipsis, Lock } from '@lucide/vue'
import { useQuery } from '@tanstack/vue-query'
import {
  computed,
  h,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  toRef,
  watch,
  type VNode,
} from 'vue'
import { useI18n } from 'vue-i18n'
import { onBeforeRouteLeave, onBeforeRouteUpdate, useRouter } from 'vue-router'
import type {
  AccountDto,
  MoneyDto,
  DateText,
  RegisterEntryDto,
  RegisterFilterDto,
  RegisterQueryDto,
  RegisterScopeDto,
  RowStatusDto,
  SignModeDto,
  TransactionDto,
  TransactionEditDto,
} from '@/api/generated/types'
import { useClient } from '@/api'
import type { OcashError } from '@/api/errors'
import { presentError } from '@/api/present'
import { localToday, useAllAccounts, useAllCommodities, useBookOverview } from '@/api/queries'
import { toMenuItem, useCommandRegistry } from '@/commands/registry'
import { showUndoToast } from '@/commands/undo'
import OBadge from '@/design-system/components/OBadge.vue'
import OButton from '@/design-system/components/OButton.vue'
import ODate from '@/design-system/components/ODate.vue'
import OEmptyState from '@/design-system/components/OEmptyState.vue'
import OIcon from '@/design-system/components/OIcon.vue'
import OIconButton from '@/design-system/components/OIconButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OContextMenu from '@/design-system/components/OContextMenu.vue'
import OMenu from '@/design-system/components/OMenu.vue'
import OSkeleton from '@/design-system/components/OSkeleton.vue'
import OTable from '@/design-system/components/OTable.vue'
import OTooltip from '@/design-system/components/OTooltip.vue'
import { notePreview } from './note'
import type { MenuItem } from '@/design-system/components/menu'
import { useToast } from '@/design-system/components/toast'
import { columnTemplate, type ActivateAt, type OColumn } from '@/design-system/components/table'
import { useFormat } from '@/i18n/context'
import { commodityView, type CommodityView } from '@/i18n/format/commodity'
import { formatMoney, formatPrice } from '@/i18n/format/money'
import { formatDecimal } from '@/i18n/format/number'
import { amountSpeech } from '@/i18n/format/speech'
import { searchTerms } from '@/lib/search-terms'
import { usePlatform } from '@/platform/platform'
import ViewHeader from '@/shell/ViewHeader.vue'
import { useDraftsStore } from '@/stores/drafts'
import { usePrefsStore } from '@/stores/prefs'
import { useRegisterFilters } from '@/stores/register-filters'
import { useSearchSession } from '@/features/search/session'
import { DEFAULT_SEARCH_URL } from '@/features/search/url'
import { useConnectionStore } from '@/stores/connection'
import { useRegisterSession } from '@/stores/register-session'
import { useShellStore } from '@/stores/shell'
import EntryRow from './EntryRow.vue'
import { fromDto, type EntryFormState, type EntrySnapshot } from './entry-form'
import type { EntryLayout } from './entry-layout'
import { defaultDirection } from './entry-options'
import { useEntry } from './use-entry'
import FilterBar from './FilterBar.vue'
import GoToDateDialog from './GoToDateDialog.vue'
import { parseFiscalStart, periodRange } from './period'
import { useTransactionActions } from './actions'
import { registerCommands, type RegisterOps } from './commands'
import VoidDialog from './VoidDialog.vue'
import {
  amountTone,
  categoryCell,
  directionsFor,
  fullName,
  registerColumns,
  rowAccount,
  statusIcon,
  type ColumnId,
} from './present'
import RegisterAmount from './RegisterAmount.vue'
import RegisterSummary from './RegisterSummary.vue'
import { useRegister, useRegisterSummary } from './use-register'

/** An account's register (FEAT-REGISTER 1–4, 8, 11, 12). The selection lives in the URL. */
const props = defineProps<{ account: AccountDto; transactionId: string | null }>()
const i18n = useI18n()
const { t } = i18n
const router = useRouter()
const prefs = usePrefsStore()
const registry = useCommandRegistry()
const platform = usePlatform()
const ctx = useFormat()
const accounts = useAllAccounts()
const commodities = useAllCommodities()
const overview = useBookOverview()

const byId = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
const views = computed(
  () => new Map((commodities.data.value ?? []).map((c) => [c.id, commodityView(c)])),
)
const UNKNOWN: CommodityView = { kind: 'currency', code: 'XXX', scale: 2 }
const viewOf = (id: string): CommodityView => views.value.get(id) ?? UNKNOWN
const codeOf = (v: CommodityView) => (v.kind === 'currency' ? v.code : v.symbol)

const id = computed(() => props.account.id)
const children = computed(() => (accounts.data.value ?? []).filter((a) => a.parent === id.value))
const include = computed(
  () => props.account.placeholder || prefs.prefs.includeSubaccounts[id.value] === true,
)
/** The account and, with Include sub-accounts, its descendants (a tree walk, not accounting). */
const scopeIds = computed<ReadonlySet<string>>(() => {
  const ids = new Set([id.value])
  if (!include.value) return ids
  const all = accounts.data.value ?? []
  for (let added = true; added;) {
    added = false
    for (const a of all) {
      if (a.parent !== null && ids.has(a.parent) && !ids.has(a.id)) {
        ids.add(a.id)
        added = true
      }
    }
  }
  return ids
})
const expert = computed(() => prefs.prefs.expert)
const oldestFirst = computed(() => prefs.prefs.registerOrder === 'oldest_first')
const sign = computed<SignModeDto>(() => (expert.value ? 'expert' : 'plain'))
const scope = computed<RegisterScopeDto>(() => ({
  account: id.value,
  include_subaccounts: include.value,
}))
const today = localToday()
const filters = useRegisterFilters()
const searchSession = useSearchSession()
/** The filter as the core takes it (FEAT-REGISTER 9); null while everything is at its default. */
const filter = computed<RegisterFilterDto | null>(() => {
  const f = filters.get(id.value)
  const fiscal = parseFiscalStart(overview.data.value?.settings.fiscal_year_start)
  const range = periodRange(f.period, today, fiscal, f.custom)
  // The terms are the one tokenizer's (FEAT-SEARCH 3.1); the core matches them.
  const terms = searchTerms(f.text, ctx.value.formats)
  if (range.from === null && range.to === null && terms.length === 0 && f.status === null)
    return null
  return { from: range.from, to: range.to, terms, status: f.status }
})
const filterActive = computed(() => filter.value !== null)
function clearFilters() {
  filters.clear(id.value)
}
const query = computed<RegisterQueryDto>(() => ({
  scope: scope.value,
  order: prefs.prefs.registerOrder,
  sign: sign.value,
  filter: filter.value,
}))
const reg = useRegister(query)
const summary = useRegisterSummary(scope, sign)

// --- The entry row (FEAT-REGISTER 5; M7b plan decisions 9, 12) ---
const session = useRegisterSession()
const shellStore = useShellStore()
const connection = useConnectionStore()
watch(
  id,
  (a) => {
    session.shown(a)
  },
  { immediate: true },
)
const commodityById = computed(() => new Map((commodities.data.value ?? []).map((c) => [c.id, c])))
const commodityOf = (account: string) => {
  const a = byId.value.get(account)
  return a === undefined ? undefined : commodityById.value.get(a.commodity)
}
/** A new entry's transaction currency: the account's, or the book's for a security (§5.6). */
const entryCurrency = computed(() => {
  const own = commodityById.value.get(props.account.commodity)
  if (own?.is_currency) return own
  const dc = overview.data.value?.settings.default_currency
  return dc === undefined ? undefined : commodityById.value.get(dc)
})
const language = computed(() => prefs.language)
const showNumber = computed(() => expert.value || (summary.data.value?.has_numbers ?? false))
const entryRow = ref<{
  focus: () => Promise<void>
  fill: (form: EntryFormState) => Promise<void>
  save: () => Promise<void>
  discard: () => void
  dirty: () => boolean
  snapshot: () => EntrySnapshot
  restore: (s: EntrySnapshot) => void
  hasFocus: () => boolean
  split: () => Promise<void>
  removeLine: () => void
  canSplit: () => boolean
  splitLine: () => string | null
} | null>(null)
function onButton(): boolean {
  const el = document.activeElement
  return el instanceof HTMLButtonElement && el.getAttribute('role') !== 'radio'
}
function addTransaction() {
  void entryRow.value?.focus()
}

// --- Edit rows and the register's draft (FEAT-REGISTER 10.2–10.4, 10.8; plan decision 11) ---
const client = useClient()
const toast = useToast()
const drafts = useDraftsStore()
const draftRoute = computed(() => `/accounts/${id.value}`)
/** The register's one unsaved transaction, kept in the drafts store (UX-APP-SHELL 4.6). */
interface EditDraft {
  kind: 'edit'
  transactionId: string
  initial: EntryFormState
  form: EntryFormState
  reconciled: boolean
  error: OcashError | null
  /** The transaction as stored (Edit splits keeps its ids, states and notes). */
  stored: TransactionDto | null
}
const isEditDraft = (d: unknown): d is EditDraft =>
  typeof d === 'object' && d !== null && (d as { kind?: unknown }).kind === 'edit'
/** Only the register's own kind of draft; the store holds drafts of other views too. */
const draft = computed(() => {
  const d = drafts.get(draftRoute.value)?.data
  return isEditDraft(d) ? d : undefined
})
/** The edit row's state lives here, so the virtualiser may unmount the row without loss. */
const editEntry = useEntry({
  register: toRef(props, 'account'),
  query,
  sign,
  commodityOf,
  commodity: (c) => commodityById.value.get(c),
  currency: entryCurrency,
})
const editing = ref<string | null>(null)
/** Another edit or entry was started while the draft exists (§10.4). */
const blocked = ref(false)
const editRow = ref<{
  focus: () => Promise<void>
  focusAt: (column: string | null, line: number | null) => Promise<void>
  save: () => Promise<void>
  hasFocus: () => boolean
} | null>(null)
const isDraft = computed(
  () => draft.value !== undefined && draft.value.transactionId === editing.value,
)
/**
 * A new entry left unfinished is a draft of its own, beside an edit's (UX-APP-SHELL 4.6
 * item 6): kept when the register is left, shown in the entry row again on return.
 */
const entryDraftRoute = computed(() => `${draftRoute.value}?entry=new`)
interface EntryDraft extends EntrySnapshot {
  kind: 'new'
}
const isEntryDraft = (d: unknown): d is EntryDraft =>
  typeof d === 'object' && d !== null && (d as { kind?: unknown }).kind === 'new'
function keepEntryDraft() {
  const row = entryRow.value
  if (row === null || !row.dirty()) return
  const data: EntryDraft = { kind: 'new', ...row.snapshot() }
  drafts.put({
    route: entryDraftRoute.value,
    accountId: id.value,
    accountName: props.account.name,
    data,
  })
}
/** The entry row holds the draft again once it is shown; it is kept anew on leaving. */
watch(
  [entryRow, id],
  ([row]) => {
    const d = drafts.get(entryDraftRoute.value)?.data
    if (row === null || !isEntryDraft(d)) return
    row.restore(d)
    drafts.discard(entryDraftRoute.value)
  },
  { immediate: true },
)
/** Enter in the grid reaches both the shortcut and the grid's activate: start once. */
let starting = false

function snapshot(): EditDraft | null {
  if (editing.value === null) return null
  return {
    kind: 'edit',
    transactionId: editing.value,
    initial: editEntry.initial.value,
    form: editEntry.form.value,
    reconciled: editEntry.reconciled.value,
    error: editEntry.coreError.value,
    stored: editEntry.stored.value,
  }
}
function keepDraft() {
  const d = snapshot()
  if (d === null) return
  drafts.put({
    route: draftRoute.value,
    accountId: id.value,
    accountName: props.account.name,
    data: d,
  })
}
function closeEdit() {
  editing.value = null
  blocked.value = false
  editEntry.start()
}
/** Focuses the edit row: Description, or the field of the column double-clicked (§10.2). */
async function focusEdit(at: ActivateAt | null = null) {
  await nextTick()
  if (at === null || at.column === null) await editRow.value?.focus()
  else await editRow.value?.focusAt(at.column, at.line)
}
function finishSaved(commit: TransactionEditDto | null) {
  const back = editRow.value?.hasFocus() ?? false
  drafts.discard(draftRoute.value)
  closeEdit()
  if (commit?.reconciled_split_changed) showUndoToast(t('register.toast.reconciled_changed'))
  if (back) focusGrid()
}
const tableBox = ref<HTMLElement | null>(null)
/** A closed edit row takes its focus with it: keyboard users carry on in the grid (AC27). */
function focusGrid() {
  void nextTick(() => {
    tableBox.value?.querySelector<HTMLElement>('[role="grid"]')?.focus()
  })
}
/** Leaving the edit row (§10.3): a valid change saves; an invalid one or a failed save stays. */
async function leaveEdit(): Promise<'closed' | 'saved' | 'draft'> {
  if (editing.value === null) return 'closed'
  if (!editEntry.dirty.value) {
    drafts.discard(draftRoute.value)
    closeEdit()
    return 'closed'
  }
  const r = connection.readOnly ? 'failed' : await editEntry.save()
  if (r === 'saved') {
    finishSaved(editEntry.lastCommit.value)
    return 'saved'
  }
  keepDraft()
  return 'draft'
}
/** While a draft exists, nothing new starts; the draft row says why (§10.4). */
function blockedByDraft(): boolean {
  if (draft.value === undefined) return false
  blocked.value = true
  return true
}
async function formOf(e: RegisterEntryDto): Promise<EntryFormState | null> {
  try {
    const view = await client.call('entry_form', {
      transaction: e.transaction.id,
      account: rowAccount(e, scopeIds.value) ?? id.value,
      sign: sign.value,
    })
    editEntry.reconciled.value = view.reconciled
    return fromDto(view.form, {
      defaultDirection: defaultDirection(props.account),
    })
  } catch (err) {
    report(err)
    return null
  }
}
async function startEdit(e: RegisterEntryDto, at: ActivateAt | null = null) {
  const txn = e.transaction.id
  if (e.transaction.void !== null || connection.readOnly || editing.value === txn || starting)
    return
  if (blockedByDraft()) return
  starting = true
  try {
    if ((await leaveEdit()) === 'draft') {
      blocked.value = true
      return
    }
    const form = await formOf(e)
    if (form === null) return
    editEntry.load(form, { reconciled: editEntry.reconciled.value, stored: e.transaction })
    editing.value = txn
  } finally {
    starting = false
  }
  await focusEdit(at)
}
/** Shows a kept edit again: Undo after Esc, or the draft when the register is shown. */
async function restoreEdit(d: EditDraft, opts: { attempted: boolean; focus: boolean }) {
  editEntry.load(d.initial, {
    form: d.form,
    reconciled: d.reconciled,
    attempted: opts.attempted,
    error: d.error,
    stored: d.stored,
  })
  editing.value = d.transactionId
  // The row has to be on screen to be edited: selecting it scrolls there.
  if (props.transactionId !== d.transactionId)
    await router.replace(`/accounts/${id.value}/transactions/${d.transactionId}`)
  if (opts.focus) await focusEdit()
}
/** Esc (§10.2): back to the stored values; Undo in the toast brings the edit back. */
function cancelEdit() {
  const kept = snapshot()
  const changed = editEntry.dirty.value
  const back = editRow.value?.hasFocus() ?? false
  drafts.discard(draftRoute.value)
  closeEdit()
  if (back) focusGrid()
  if (kept === null || !changed) return
  toast.show({
    text: t('register.toast.discarded'),
    action: {
      label: t('command.history.undo'),
      run: async () => {
        if (editing.value !== null && (await leaveEdit()) === 'draft') return
        await restoreEdit(kept, { attempted: false, focus: true })
      },
    },
  })
}
async function goToDraft() {
  const d = draft.value
  if (d === undefined) return
  blocked.value = false
  if (props.transactionId !== d.transactionId)
    await router.replace(`/accounts/${id.value}/transactions/${d.transactionId}`)
  await focusEdit()
}
function discardDraft() {
  drafts.discard(draftRoute.value)
  closeEdit()
}
/** Duplicate (§10.8): the entry row, filled, with today's date; nothing saves until Enter. */
async function duplicate(e: RegisterEntryDto) {
  if (blockedByDraft()) return
  const form = await formOf(e)
  if (form === null) return
  await entryRow.value?.fill({
    ...form,
    transaction: null,
    number: '',
    date: localToday(),
    lines: form.lines.map((l) => ({ ...l, split: null })),
  })
}
function onActivate(r: DisplayRow, at: ActivateAt) {
  if (r.kind === 'entry') void startEdit(r.entry, at)
}
// Leaving the register never waits on the user: it saves, or keeps the draft (decision 11).
onBeforeRouteLeave(async () => {
  keepEntryDraft()
  await leaveEdit()
})
onBeforeRouteUpdate(async (to, from) => {
  if (to.params.accountId === from.params.accountId) return
  keepEntryDraft()
  await leaveEdit()
})
// Coming back to the register shows its draft again, in edit state with its errors (§10.3).
watch(
  id,
  () => {
    const d = draft.value
    if (d !== undefined) void restoreEdit(d, { attempted: true, focus: false })
    else if (editing.value !== null) closeEdit()
  },
  { immediate: true },
)

const isCategory = computed(
  () => props.account.class === 'income' || props.account.class === 'expense',
)
const own = computed(() => viewOf(props.account.commodity))
const security = computed(() => own.value.kind === 'security')
const mixed = computed(() => summary.data.value?.mixed ?? false)
const directions = computed(() => directionsFor(props.account))

// --- The "Upcoming" divider (§2.4, plan decision 13) ---
const upcomingExists = computed(() => (summary.data.value?.including_upcoming ?? null) !== null)
const lastBeforeToday = useQuery({
  queryKey: computed(() => ['register_divider', query.value, today] as const),
  queryFn: () => reg.positionOfDate(today),
  enabled: upcomingExists,
})
const isUpcoming = (e: RegisterEntryDto | null | undefined) =>
  e !== null && e !== undefined && e.transaction.post_date > today
/** The display position the divider takes, or null when there's none. */
const dividerAt = computed<number | null>(() => {
  const p = lastBeforeToday.data.value
  if (!upcomingExists.value || p === undefined) return null
  // With nothing on or before today the core answers the oldest row, which is upcoming.
  const allUpcoming = isUpcoming(reg.rows.value[p])
  const at = oldestFirst.value ? (allUpcoming ? p : p + 1) : allUpcoming ? p + 1 : p
  return at <= 0 || at >= reg.matched.value ? null : at
})

type DisplayRow = { kind: 'entry'; entry: RegisterEntryDto } | { kind: 'divider' }
const DIVIDER: DisplayRow = { kind: 'divider' }
const display = computed<readonly (DisplayRow | null)[]>(() => {
  const out: (DisplayRow | null)[] = reg.rows.value.map((e) =>
    e === null ? null : { kind: 'entry', entry: e },
  )
  const at = dividerAt.value
  if (at !== null) out.splice(at, 0, DIVIDER)
  return out
})
const toDisplay = (position: number) => {
  const at = dividerAt.value
  return at !== null && position >= at ? position + 1 : position
}
const fromDisplay = (index: number) => {
  const at = dividerAt.value
  return at !== null && index > at ? index - 1 : index
}
const DIVIDER_KEY = '\u0000divider'
const rowKey = (r: DisplayRow) => (r.kind === 'divider' ? DIVIDER_KEY : r.entry.transaction.id)

// --- Expanding a transaction (FEAT-REGISTER 2.7) ---
/** Rows expanded or collapsed by hand; the rest follow Show all splits in expert mode. */
const expandedByHand = ref<ReadonlyMap<string, boolean>>(new Map())
watch(id, () => {
  expandedByHand.value = new Map()
})
const expandAll = computed(() => expert.value && prefs.prefs.showAllSplits)
const canExpand = (e: RegisterEntryDto) => e.lines.length > 0
const isExpanded = (e: RegisterEntryDto) =>
  canExpand(e) && (expandedByHand.value.get(e.transaction.id) ?? expandAll.value)
function toggleLines(e: RegisterEntryDto) {
  if (!canExpand(e)) return
  const next = new Map(expandedByHand.value)
  next.set(e.transaction.id, !isExpanded(e))
  expandedByHand.value = next
}
const linesLabel = (e: RegisterEntryDto) =>
  isExpanded(e)
    ? t(expert.value ? 'register.lines.hide_expert.expert' : 'register.lines.hide')
    : t(expert.value ? 'register.lines.show_expert.expert' : 'register.lines.show')
const R_STATE = {
  not_reconciled: 'register.split.r_state.n.expert',
  cleared: 'register.split.r_state.c.expert',
  reconciled: 'register.split.r_state.y.expert',
} as const
/** A line's account: its name with the path in a tooltip; the full name in expert mode. */
function lineAccount(account: string): VNode | string {
  const a = byId.value.get(account)
  if (a === undefined) return ''
  if (expert.value || a.parent === null) return expert.value ? fullName(a, byId.value) : a.name
  return h(OTooltip, { text: fullName(a, byId.value) }, () =>
    h('span', { class: 'register__text' }, a.name),
  )
}
/** The cells of an expanded row's lines, by column (§2.7). The core signed the values. */
function lineCells(e: RegisterEntryDto): Record<string, VNode | string>[] {
  const currency = viewOf(e.transaction.currency)
  const marker = mixed.value || e.transaction.currency !== props.account.commodity
  return e.lines.flatMap((l) => {
    const s = e.transaction.splits.find((x) => x.id === l.split)
    if (s === undefined) return []
    const cells: Record<string, VNode | string> = {
      description: h('span', { class: 'register__line-memo' }, s.memo),
      category: lineAccount(s.account),
    }
    // This account's own memo line: the row already shows its amount (§2.7).
    if (l.value === null) return [cells]
    if (expert.value) {
      const negative = l.value.startsWith('-')
      const side = h(RegisterAmount, { value: l.value, commodity: currency, marker, sign: 'never' })
      cells[negative ? 'credit' : 'debit'] = side
      cells.number = s.action ?? ''
      cells.status = t(R_STATE[s.reconcile.kind])
    } else {
      cells[security.value ? 'value' : 'amount'] = h(RegisterAmount, {
        value: l.value,
        commodity: currency,
        marker,
        sign: 'always',
      })
    }
    return [cells]
  })
}
/** The expanded lines as text, for the Category cell's screen-reader text (§2.7). */
function linesSpeech(e: RegisterEntryDto): string {
  const translate = (k: string, p?: Record<string, unknown>) => t(k, p ?? {})
  const currency = viewOf(e.transaction.currency)
  return e.lines
    .map((l) => {
      const s = e.transaction.splits.find((x) => x.id === l.split)
      const a = s === undefined ? undefined : byId.value.get(s.account)
      const account = a?.name ?? ''
      const memo = s?.memo ?? ''
      // The lines are aria-hidden in the table: their memos reach screen readers only here.
      if (l.value === null) return t('register.lines.speech_memo', { account, memo })
      const amount = amountSpeech(l.value, currency, ctx.value, translate)
      return memo === ''
        ? t('register.lines.speech', { account, amount })
        : t('register.lines.speech_with_memo', { account, amount, memo })
    })
    .join('; ')
}
const rowLines = (r: DisplayRow) =>
  r.kind === 'entry' && isExpanded(r.entry) && editing.value !== r.entry.transaction.id
    ? lineCells(r.entry)
    : []

// --- Cells ---
/**
 * The transaction's note below the description (§3.1). A note of several lines shows its
 * first line ending in "…", the full text in a tooltip and for screen readers.
 */
function noteNode(notes: string | null): VNode | null {
  const preview = notePreview(notes)
  if (preview === null || notes === null) return null
  if (!preview.more) return h('span', { class: 'register__note' }, preview.first)
  return h('span', { class: 'register__note' }, [
    h(OTooltip, { text: notes }, () => h('span', { 'aria-hidden': 'true' }, `${preview.first}…`)),
    h('span', { class: 'o-visually-hidden' }, notes),
  ])
}

function flowAmount(m: MoneyDto): VNode {
  const negative = m.amount.startsWith('-')
  return h(RegisterAmount, {
    value: m.amount,
    commodity: viewOf(m.commodity),
    marker: mixed.value,
    sign: 'always',
    direction: t(negative ? directions.value.minus : directions.value.plus),
    tinted: amountTone(props.account, m.amount) === 'positive',
  })
}

function voidedAmounts(e: RegisterEntryDto): VNode {
  const translate = (k: string, p?: Record<string, unknown>) => t(k, p ?? {})
  return h(
    'span',
    { class: 'register__amounts' },
    e.voided_amounts.flatMap((m) => {
      const view = viewOf(m.commodity)
      const text = mixed.value
        ? formatMoney(m.amount, view, ctx.value, { sign: 'always' })
        : formatDecimal(m.amount, ctx.value.formats, view.scale, 'exceptZero')
      return [
        h('s', { 'aria-hidden': 'true' }, text),
        h(
          'span',
          { class: 'o-visually-hidden' },
          t('register.voided_speech', {
            amount: amountSpeech(m.amount, view, ctx.value, translate),
          }),
        ),
      ]
    }),
  )
}

function amounts(e: RegisterEntryDto, pick: (m: MoneyDto) => VNode | null): VNode {
  return h(
    'span',
    { class: 'register__amounts' },
    e.amounts.map(pick).filter((n): n is VNode => n !== null),
  )
}

function expertSide(e: RegisterEntryDto, side: 'debit' | 'credit'): VNode | string {
  if (e.transaction.void !== null) return side === 'debit' ? voidedAmounts(e) : ''
  return amounts(e, (m) => {
    const negative = m.amount.startsWith('-')
    if ((side === 'credit') !== negative || /^-?0*\.?0*$/.test(m.amount)) return null
    return h(RegisterAmount, {
      value: m.amount,
      commodity: viewOf(m.commodity),
      marker: mixed.value,
      sign: 'never',
    })
  })
}

function balanceCell(e: RegisterEntryDto): VNode | string {
  return e.balance === null
    ? ''
    : h(RegisterAmount, { value: e.balance, commodity: own.value, sign: 'auto' })
}

function categoryNode(e: RegisterEntryDto): VNode | string {
  const c = categoryCell(e, scopeIds.value, byId.value, expert.value, (k, p) => t(k, p ?? {}))
  const label =
    c.tooltip === null
      ? c.text
      : h(OTooltip, { text: c.tooltip }, () => h('span', { class: 'register__text' }, c.text))
  if (!canExpand(e) || e.transaction.void !== null) return label
  const expanded = isExpanded(e)
  // The disclosure of §2.7; its double click mustn't start an edit.
  return h('span', { class: 'register__category' }, [
    h(OIconButton, {
      label: linesLabel(e),
      icon: expanded ? ChevronDown : ChevronRight,
      'aria-expanded': String(expanded),
      class: 'register__disclosure',
      onClick: (ev: MouseEvent) => {
        ev.stopPropagation()
        toggleLines(e)
      },
      onDblclick: (ev: MouseEvent) => {
        ev.stopPropagation()
      },
    }),
    h('span', { class: 'register__text' }, c.text),
    expanded ? h('span', { class: 'o-visually-hidden' }, linesSpeech(e)) : null,
  ])
}

function accountNode(e: RegisterEntryDto): string {
  const one = rowAccount(e, scopeIds.value)
  if (one !== null) return byId.value.get(one)?.name ?? ''
  const names = new Set(
    e.transaction.splits
      .filter((s) => scopeIds.value.has(s.account))
      .map((s) => byId.value.get(s.account)?.name ?? ''),
  )
  return [...names].join(', ')
}

const defaultCurrency = computed(() => {
  const dc = overview.data.value?.settings.default_currency
  return dc === undefined ? '' : codeOf(viewOf(dc))
})

const CELLS: Record<
  ColumnId,
  { header: () => string; numeric?: boolean; cell: (e: RegisterEntryDto) => VNode | string }
> = {
  date: {
    header: () => t('register.column.date'),
    cell: (e) => h(ODate, { value: e.transaction.post_date }),
  },
  number: { header: () => t('register.column.number'), cell: (e) => e.transaction.number ?? '' },
  description: {
    header: () => t('register.column.description'),
    cell: (e) => {
      return h('span', { class: 'register__description' }, [
        h('span', { class: 'register__line' }, [
          h('span', { class: 'register__text' }, e.transaction.description),
          e.transaction.void !== null ? h(OBadge, null, () => t('register.voided')) : null,
        ]),
        noteNode(e.transaction.notes),
      ])
    },
  },
  account: { header: () => t('register.column.account'), cell: accountNode },
  category: {
    header: () => t(expert.value ? 'register.column.transfer.expert' : 'register.column.category'),
    cell: categoryNode,
  },
  status: {
    header: () => t(expert.value ? 'register.column.r.expert' : 'register.column.status'),
    cell: (e) => {
      const s = statusIcon(statusOf(e))
      // Clicking the status toggles cleared, like C (FEAT-REGISTER 10.9).
      return h(
        'span',
        {
          class: 'register__status',
          onClick: () => {
            toggleClearedOn(e)
          },
        },
        [
          s.icon === null
            ? null
            : h(OIcon, { icon: s.icon === 'check' ? Check : Lock, label: t(s.label) }),
        ],
      )
    },
  },
  amount: {
    header: () =>
      mixed.value
        ? t('register.column.amount_mixed')
        : t('register.column.amount', { currency: codeOf(own.value) }),
    numeric: true,
    cell: (e) => (e.transaction.void !== null ? voidedAmounts(e) : amounts(e, flowAmount)),
  },
  debit: {
    header: () => t('register.column.debit.expert'),
    numeric: true,
    cell: (e) => expertSide(e, 'debit'),
  },
  credit: {
    header: () => t('register.column.credit.expert'),
    numeric: true,
    cell: (e) => expertSide(e, 'credit'),
  },
  shares: {
    header: () => t('register.column.shares'),
    numeric: true,
    cell: (e) =>
      e.transaction.void !== null
        ? voidedAmounts(e)
        : amounts(e, (m) =>
            h(RegisterAmount, { value: m.amount, commodity: viewOf(m.commodity), sign: 'always' }),
          ),
  },
  price: {
    header: () => t('register.column.price'),
    numeric: true,
    cell: (e) =>
      e.security?.price == null
        ? ''
        : formatPrice(e.security.price, viewOf(e.transaction.currency), ctx.value),
  },
  value: {
    header: () => t('register.column.value', { currency: defaultCurrency.value }),
    numeric: true,
    cell: (e) =>
      e.security === null
        ? ''
        : h(RegisterAmount, { value: e.security.value, commodity: viewOf(e.transaction.currency) }),
  },
  balance: { header: () => t('register.column.balance'), numeric: true, cell: balanceCell },
  held: { header: () => t('register.column.held'), numeric: true, cell: balanceCell },
}

const columnIds = computed(() =>
  registerColumns({
    expert: expert.value,
    security: security.value,
    category: isCategory.value,
    numbers: summary.data.value?.has_numbers ?? false,
    subaccounts: include.value,
    mixed: mixed.value,
  }),
)
const columns = computed<OColumn<DisplayRow>[]>(() =>
  columnIds.value.map((cid) => {
    const def = CELLS[cid]
    return {
      id: cid,
      header: def.header(),
      ...(def.numeric ? { numeric: true } : {}),
      ...SIZES[cid],
      cell: (r: DisplayRow) => (r.kind === 'entry' ? def.cell(r.entry) : ''),
    }
  }),
)

/** Column minimum widths from the spacing scale (no column text is cut, NFR-I18N-AC16). */
const SIZES: Record<ColumnId, { width?: string; minWidth?: string }> = {
  date: { minWidth: 'calc(var(--o-space-9) * 1.5)' },
  number: { minWidth: 'calc(var(--o-space-9) * 1.25)' },
  description: { minWidth: 'calc(var(--o-space-9) * 2.5)' },
  account: { minWidth: 'calc(var(--o-space-9) * 2.5)' },
  category: { minWidth: 'calc(var(--o-space-9) * 2.5)' },
  status: { minWidth: 'calc(var(--o-space-9) * 1.25)' },
  amount: { minWidth: 'calc(var(--o-space-9) * 1.75)' },
  debit: { minWidth: 'calc(var(--o-space-9) * 1.75)' },
  credit: { minWidth: 'calc(var(--o-space-9) * 1.75)' },
  shares: { minWidth: 'calc(var(--o-space-9) * 1.75)' },
  price: { minWidth: 'calc(var(--o-space-9) * 1.75)' },
  value: { minWidth: 'calc(var(--o-space-9) * 1.75)' },
  balance: { minWidth: 'calc(var(--o-space-9) * 1.75)' },
  held: { minWidth: 'calc(var(--o-space-9) * 1.75)' },
}

// --- The entry row in the table's columns (FEAT-REGISTER 5.10) ---
const template = computed(() => columnTemplate(columnIds.value.map((cid) => SIZES[cid])))
/** The table's scrollbar width, matched beside the entry row, and whether it scrolls sideways. */
const gutter = ref(0)
const sideways = ref(false)
let resize: ResizeObserver | null = null
function measure() {
  const grid = tableBox.value?.querySelector<HTMLElement>('[role="grid"]')
  // Without layout (jsdom) there is nothing to measure.
  if (!grid || grid.clientWidth === 0) return
  // Its width beyond the content box: the two 1px borders and the vertical scrollbar.
  gutter.value = Math.max(grid.offsetWidth - grid.clientWidth - 2, 0)
  sideways.value = grid.scrollWidth > grid.clientWidth + 1
}
watch(tableBox, (box) => {
  resize?.disconnect()
  if (!box || typeof ResizeObserver === 'undefined') return
  resize = new ResizeObserver(measure)
  resize.observe(box)
  const grid = box.querySelector('[role="grid"]')
  if (grid) {
    resize.observe(grid)
    const spacer = grid.querySelector('.o-table__spacer')
    if (spacer) resize.observe(spacer)
  }
  measure()
})
onMounted(measure)
onBeforeUnmount(() => resize?.disconnect())
/** The entry row lines up with the table, unless there is none or it scrolls sideways. */
const tableShown = computed(
  () => !reg.isPending.value && reg.matched.value > 0 && !reg.isError.value,
)
const entryLayout = computed<EntryLayout>(() =>
  tableShown.value && !sideways.value ? 'columns' : 'stacked',
)
const entryStyle = computed(() => ({
  '--o-table-columns': template.value,
  '--entry-gutter': `${String(gutter.value)}px`,
}))

// --- Selection (plan decision 11) ---
const table = ref<{
  scrollToIndex: (i: number, align?: 'start' | 'center' | 'auto') => void
} | null>(null)
const scrollTarget = ref<number | null>(null)
let selectedHere: string | null = null

/**
 * The row just selected here, until the route reports it: a context menu opened by the
 * same right-click must act on that row, not on the one the URL still names.
 */
const justSelected = ref<string | null>(null)

function onSelect(key: string) {
  if (key === DIVIDER_KEY) return
  if (editing.value !== null && key !== editing.value) void leaveEdit()
  selectedHere = key
  justSelected.value = key
  void router.replace(`/accounts/${id.value}/transactions/${key}`)
}

watch(
  () => props.transactionId,
  async (txn) => {
    // The route has caught up (or moved elsewhere): it is the selection again.
    justSelected.value = null
    if (txn === null || txn === selectedHere) return
    let position: number | null
    try {
      position = await reg.positionOf(txn)
    } catch {
      // The register's own error state reports a failing book; the URL stays as it is.
      return
    }
    if (position === null) {
      void router.replace(`/accounts/${id.value}`)
      return
    }
    reg.setRange(position, position)
    scrollTarget.value = position
  },
  { immediate: true },
)
// After a change of filter, order or scope, find the selected row in the new rows. A row
// the filter now hides stays named in the URL, unselected in view, until the filter changes.
watch(reg.generation, async () => {
  const txn = props.transactionId
  if (txn === null) return
  let position: number | null
  try {
    position = await reg.positionOf(txn)
  } catch {
    return
  }
  if (position === null) return
  reg.setRange(position, position)
  scrollTarget.value = position
})
watch([scrollTarget, table, dividerAt], ([target, tbl]) => {
  if (target === null || tbl === null) return
  tbl.scrollToIndex(toDisplay(target), 'center')
  scrollTarget.value = null
})

/** Go to date… selects the row at the position once its page has arrived. */
const selectAt = ref<number | null>(null)
watch([selectAt, () => reg.rows.value], ([at, rows]) => {
  if (at === null) return
  const row = rows[at]
  if (row === null || row === undefined) return
  selectAt.value = null
  onSelect(row.transaction.id)
})
const goToDateOpen = ref(false)
async function goToDate(date: DateText) {
  goToDateOpen.value = false
  const position = await reg.positionOfDate(date)
  if (reg.matched.value === 0) return
  reg.setRange(position, position)
  scrollTarget.value = position
  selectAt.value = position
}

function onRange(start: number, end: number) {
  reg.setRange(fromDisplay(start), fromDisplay(end))
}

// --- Commands and the overflow menu (plan decisions 15, 16) ---
function toggleSubaccounts() {
  prefs.set('includeSubaccounts', {
    ...prefs.prefs.includeSubaccounts,
    [id.value]: !include.value,
  })
}
function reverseOrder() {
  prefs.set('registerOrder', oldestFirst.value ? 'newest_first' : 'oldest_first')
}
// --- Row commands (FEAT-REGISTER 10) ---
const actions = useTransactionActions()
/** Statuses on their way to the core: shown at once, dropped once the rows refresh (P6). */
const pendingStatus = ref<ReadonlyMap<string, RowStatusDto>>(new Map())
const statusOf = (e: RegisterEntryDto): RowStatusDto =>
  pendingStatus.value.get(e.transaction.id) ?? e.status
const rowError = ref<string | null>(null)
function report(e: unknown) {
  const err = e as OcashError
  rowError.value = presentError(
    err,
    (k, p) => t(k, p ?? {}),
    (k) => i18n.te(k),
  ).message
}
async function attempt(run: () => Promise<void>) {
  rowError.value = null
  try {
    await run()
  } catch (e) {
    report(e)
  }
}
function withStatus(txn: string, status: RowStatusDto | null) {
  const next = new Map(pendingStatus.value)
  if (status === null) next.delete(txn)
  else next.set(txn, status)
  pendingStatus.value = next
}

/** The selected row, when its page is loaded. */
const selectedEntry = computed<RegisterEntryDto | null>(() => {
  const txn = justSelected.value ?? props.transactionId
  if (txn === null) return null
  return reg.rows.value.find((e) => e?.transaction.id === txn) ?? null
})
const voiding = ref<RegisterEntryDto | null>(null)
const filterBar = ref<{ focusText: () => void } | null>(null)
const otherMenu = ref<{ open: boolean; entry: RegisterEntryDto | null; others: string[] }>({
  open: false,
  entry: null,
  others: [],
})
function openOther(entry: RegisterEntryDto, account: string) {
  void router.push(`/accounts/${account}/transactions/${entry.transaction.id}`)
}

const ops: RegisterOps = {
  canToggleSubaccounts: () => children.value.length > 0 && !props.account.placeholder,
  toggleSubaccounts,
  oldestFirst: () => oldestFirst.value,
  reverseOrder,
  goToDate: () => {
    goToDateOpen.value = true
  },
  searchAll: () => {
    const f = filters.get(id.value)
    void searchSession.open(f.text, {
      ...DEFAULT_SEARCH_URL,
      period: f.period,
      from: f.custom.from,
      to: f.custom.to,
    })
  },
  filterActive: () => filterActive.value,
  clearFilters,
  focusFilter: () => {
    filterBar.value?.focusText()
  },
  remove: (e) => void attempt(() => actions.remove(e)),
  openVoid: (e) => {
    voiding.value = e
  },
  unvoid: (e) => void attempt(() => actions.unvoid(e)),
  setCleared: (account, e, cleared) => {
    const txn = e.transaction.id
    withStatus(txn, cleared ? 'cleared' : 'not_reconciled')
    void attempt(() => actions.setCleared(account, e, cleared)).finally(() => {
      withStatus(txn, null)
    })
  },
  goToOther: (e, others) => {
    if (others.length === 1) openOther(e, others[0] as string)
    else otherMenu.value = { open: true, entry: e, others }
  },
  status: statusOf,
  // A focused button keeps Enter for its own click (Split, Remove line); radios don't.
  editing: () =>
    (editActive() && editEntry.dirty.value) ||
    ((entryRow.value?.dirty() ?? false) &&
      (shellStore.paletteOpen || ((entryRow.value?.hasFocus() ?? false) && !onButton()))),
  saveEntry: () => void (editActive() ? editRow.value?.save() : entryRow.value?.save()),
  discardEntry: () => {
    if (editActive()) cancelEdit()
    else entryRow.value?.discard()
  },
  readOnly: () => connection.readOnly,
  expert: () => expert.value,
  canSplit: () =>
    (entryRow.value?.canSplit() ?? false) && (entryRow.value?.hasFocus() || shellStore.paletteOpen),
  split: () => void entryRow.value?.split(),
  canRemoveSplitLine: () =>
    (entryRow.value?.splitLine() ?? null) !== null &&
    (entryRow.value?.hasFocus() || shellStore.paletteOpen),
  removeSplitLine: () => entryRow.value?.removeLine(),
  canEditFromFocus: () => {
    if (shellStore.paletteOpen) return true
    const el = document.activeElement
    if (el instanceof HTMLButtonElement || el instanceof HTMLAnchorElement) return false
    return el?.closest('[data-entry-editor]') == null
  },
  edit: (e) => void startEdit(e),
  linesShown: isExpanded,
  toggleLines,
  showAllSplits: () => prefs.prefs.showAllSplits,
  toggleShowAllSplits: () => {
    prefs.set('showAllSplits', !prefs.prefs.showAllSplits)
    expandedByHand.value = new Map()
  },
  duplicate: (e) => void duplicate(e),
  showHistory: (e) => void router.push(`/history/transactions/${e.transaction.id}`),
}
/** The edit row is open and has focus (or the palette acts on it), not on one of its buttons. */
function editActive(): boolean {
  if (editing.value === null) return false
  return shellStore.paletteOpen || ((editRow.value?.hasFocus() ?? false) && !onButton())
}
const context = {
  account: () => props.account,
  scope: () => scopeIds.value,
  ops,
}
const unregister = registry.register(
  registerCommands({ ...context, selected: () => selectedEntry.value }),
)
/** The status icon runs the same command as C, for the row that was clicked. */
function toggleClearedOn(e: RegisterEntryDto) {
  const cmd = registerCommands({ ...context, selected: () => e }).find(
    (c) => c.id === 'transaction.toggleCleared',
  )
  if (!cmd) return
  if (cmd.available()) void cmd.run()
  else {
    const reason = cmd.unavailableReason?.() ?? null
    if (reason !== null) rowError.value = t(reason)
  }
}
async function confirmVoid(reason: string) {
  const e = voiding.value
  voiding.value = null
  if (e) await attempt(() => actions.void(e, reason))
}
const rowMenuItems = computed<MenuItem[]>(() =>
  [
    'transaction.edit',
    'transaction.duplicate',
    'transaction.delete',
    'transaction.void',
    'transaction.unvoid',
    'transaction.toggleCleared',
    'transaction.goToOther',
    'transaction.history',
  ]
    .map((cid) => registry.byId(cid))
    .filter((c) => c !== undefined && c.available())
    .map((c) => toMenuItem(c as NonNullable<typeof c>, platform, tr)),
)
const otherItems = computed<MenuItem[]>(() =>
  otherMenu.value.others.map((other) => {
    const a = byId.value.get(other)
    return {
      id: `other:${other}`,
      label: a ? fullName(a, byId.value) : other,
      run: () => {
        const e = otherMenu.value.entry
        if (e) openOther(e, other)
      },
    }
  }),
)
onBeforeUnmount(unregister)

const tr = (k: string, p?: Record<string, string>) => t(k, p ?? {})
const menuItems = computed<MenuItem[]>(() => {
  const items: MenuItem[] = []
  // Reconcile… first (FEAT-REGISTER 1.2), for accounts that can be reconciled.
  const reconcile = registry.byId('account.reconcile')
  if (reconcile?.available()) items.push(toMenuItem(reconcile, platform, tr))
  // Import statement… (FEAT-IMPORT-BANK 1.1), for accounts a statement can go into.
  const importer = registry.byId('account.importStatement')
  if (importer?.available()) items.push(toMenuItem(importer, platform, tr))
  for (const cid of ['transaction.void', 'transaction.unvoid']) {
    const c = registry.byId(cid)
    if (c?.available()) items.push(toMenuItem(c, platform, tr))
  }
  for (const cid of ['account.edit', 'account.history']) {
    const c = registry.byId(cid)
    if (c) items.push(toMenuItem(c, platform, tr))
  }
  if (children.value.length > 0) {
    items.push({
      id: 'register.includeSubaccounts',
      label: t('command.register.include_subaccounts'),
      checked: include.value,
      disabled: props.account.placeholder,
      run: toggleSubaccounts,
    })
  }
  if (expert.value) {
    items.push({
      id: 'register.showAllSplits',
      label: t('command.register.show_all_splits.expert'),
      checked: prefs.prefs.showAllSplits,
      run: ops.toggleShowAllSplits,
    })
  }
  for (const cid of ['register.reverseOrder', 'register.goToDate', 'register.searchAll']) {
    const c = registry.byId(cid)
    if (c) items.push(toMenuItem(c, platform, tr))
  }
  return items
})
const canImport = computed(() => registry.byId('account.importStatement')?.available() === true)
function importStatement() {
  void registry.byId('account.importStatement')?.run()
}
function editAccount() {
  void registry.byId('account.edit')?.run()
}

const parentPath = computed(() => {
  const full = fullName(props.account, byId.value)
  const cut = full.lastIndexOf(' › ')
  return cut < 0 ? '' : full.slice(0, cut)
})
const label = computed(() => t('register.label', { name: props.account.name }))
const count = (n: number) => formatDecimal(String(n), ctx.value.formats, 0)
const showing = computed(() =>
  t('register.filter.showing', { shown: count(reg.matched.value), total: count(reg.total.value) }),
)
</script>

<template>
  <div class="register">
    <ViewHeader :title="account.name" v-bind="parentPath ? { parentPath } : {}">
      <template #primary>
        <OButton variant="primary" @click="addTransaction">{{ t('register.entry.add') }}</OButton>
      </template>
      <template #menu>
        <OMenu :items="menuItems" :label="t('register.menu.more')">
          <template #trigger>
            <OIconButton :label="t('register.menu.more')" :icon="Ellipsis" />
          </template>
        </OMenu>
      </template>
    </ViewHeader>
    <RegisterSummary
      :summary="summary.data.value"
      :category="isCategory"
      :commodity="viewOf"
      :reconciling="account.pending_statement !== null"
      @continue="router.push(`/accounts/${account.id}/reconcile`)"
    />
    <FilterBar ref="filterBar" :account-id="account.id" :category="isCategory" />
    <p v-if="filterActive && !reg.isPending.value" class="register__showing">
      <span>{{ showing }}</span>
      <OButton variant="ghost" @click="clearFilters">{{
        t('command.register.clear_filters')
      }}</OButton>
    </p>
    <EntryRow
      v-if="!oldestFirst"
      ref="entryRow"
      :columns="columnIds"
      :layout="entryLayout"
      :style="entryStyle"
      :register="account"
      :accounts="accounts.data.value ?? []"
      :scope="scopeIds"
      :query="query"
      :sign="sign"
      :show-number="showNumber"
      :expert="expert"
      :language="language"
      :commodity-of="commodityOf"
      :currency="entryCurrency"
      :currencies="commodities.data.value ?? []"
      :quick-fill="prefs.prefs.quickFill"
      :locked="draft !== undefined"
      @locked="blocked = true"
    />
    <OInlineMessage v-if="rowError" tone="danger">{{ rowError }}</OInlineMessage>
    <OInlineMessage v-if="reg.isError.value" tone="danger">
      {{ t('register.error') }}
      <template #action>
        <OButton @click="reg.refetch()">{{ t('shell.fatal.retry') }}</OButton>
      </template>
    </OInlineMessage>
    <OSkeleton v-if="reg.isPending.value" :rows="8" />
    <OEmptyState
      v-else-if="reg.total.value === 0 && !reg.isError.value"
      :title="t('register.empty')"
      text=""
    >
      <template #actions>
        <OButton variant="primary" @click="addTransaction">{{ t('register.entry.add') }}</OButton>
        <OButton v-if="canImport" @click="importStatement">{{
          t('register.empty_import')
        }}</OButton>
        <OButton @click="editAccount">{{ t('command.account.edit') }}</OButton>
      </template>
    </OEmptyState>
    <OEmptyState
      v-else-if="reg.matched.value === 0 && filterActive && !reg.isError.value"
      :title="t('register.filter.no_results')"
      text=""
    >
      <template #actions>
        <OButton @click="clearFilters">{{ t('command.register.clear_filters') }}</OButton>
      </template>
    </OEmptyState>
    <div v-else-if="reg.matched.value > 0" ref="tableBox" class="register__table">
      <OMenu v-model:open="otherMenu.open" :items="otherItems" :label="t('register.other.label')">
        <template #trigger
          ><button
            type="button"
            class="register__other-anchor"
            tabindex="-1"
            :aria-label="t('register.other.label')"
        /></template>
      </OMenu>
      <OContextMenu :items="rowMenuItems" :disabled="rowMenuItems.length === 0">
        <OTable
          ref="table"
          :rows="display"
          :columns="columns"
          :row-key="rowKey"
          :label="label"
          :selected="transactionId"
          :divider="(r: DisplayRow) => (r.kind === 'divider' ? t('register.upcoming') : null)"
          :muted="(r: DisplayRow) => r.kind === 'entry' && isUpcoming(r.entry)"
          :editing="editing"
          :lines="rowLines"
          @select="onSelect"
          @range="onRange"
          @activate="onActivate"
        >
          <template #editor>
            <EntryRow
              ref="editRow"
              mode="edit"
              :columns="columnIds"
              layout="columns"
              :entry="editEntry"
              :draft="isDraft"
              :blocked="blocked"
              :register="account"
              :accounts="accounts.data.value ?? []"
              :scope="scopeIds"
              :query="query"
              :sign="sign"
              :show-number="showNumber"
              :expert="expert"
              :language="language"
              :commodity-of="commodityOf"
              :currency="entryCurrency"
              :currencies="commodities.data.value ?? []"
              :quick-fill="prefs.prefs.quickFill"
              @saved="finishSaved"
              @cancel="cancelEdit"
              @go-to-draft="goToDraft"
              @discard-draft="discardDraft"
            />
          </template>
        </OTable>
      </OContextMenu>
    </div>
    <EntryRow
      v-if="oldestFirst"
      ref="entryRow"
      :columns="columnIds"
      :layout="entryLayout"
      :style="entryStyle"
      :register="account"
      :accounts="accounts.data.value ?? []"
      :scope="scopeIds"
      :query="query"
      :sign="sign"
      :show-number="showNumber"
      :expert="expert"
      :language="language"
      :commodity-of="commodityOf"
      :currency="entryCurrency"
      :currencies="commodities.data.value ?? []"
      :quick-fill="prefs.prefs.quickFill"
      :locked="draft !== undefined"
      @locked="blocked = true"
    />
    <VoidDialog v-if="voiding" @confirm="confirmVoid" @close="voiding = null" />
    <GoToDateDialog
      v-if="goToDateOpen"
      :initial="today"
      @go="goToDate"
      @close="goToDateOpen = false"
    />
  </div>
</template>

<style scoped>
.register {
  display: flex;
  flex-direction: column;
  block-size: 100%;
  min-block-size: 0;
  /* A short window (200 % zoom) scrolls the whole register rather than squeeze the table
     to nothing under the entry row (UX-PRINCIPLES-AC10). */
  overflow-y: auto;
}
.register__showing {
  display: flex;
  align-items: center;
  gap: var(--o-space-3);
  margin: 0;
  font-size: var(--o-text-sm);
  color: var(--o-color-text-muted);
}
.register__table {
  position: relative;
  flex: 1;
  /* The header and a few rows always show. */
  min-block-size: calc(var(--o-row-height) * 6);
}
.register__other-anchor {
  position: absolute;
  inline-size: 0;
  block-size: 0;
  padding: 0;
  border: 0;
  opacity: 0;
  inset-block-start: 0;
  inset-inline-start: 0;
}
:deep(.register__status) {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-inline-size: var(--o-space-6);
  min-block-size: var(--o-space-6);
  cursor: pointer;
}
:deep(.register__description) {
  display: flex;
  flex-direction: column;
  min-inline-size: 0;
}
:deep(.register__line) {
  display: flex;
  align-items: center;
  gap: var(--o-space-2);
  min-inline-size: 0;
}
:deep(.register__text) {
  overflow: hidden;
  text-overflow: ellipsis;
}
:deep(.register__category) {
  display: flex;
  align-items: center;
  gap: var(--o-space-1);
  min-inline-size: 0;
}
:deep(.register__disclosure) {
  flex: none;
  inline-size: var(--o-space-6);
  block-size: var(--o-space-6);
}
:deep(.register__line-memo) {
  padding-inline-start: var(--o-space-4);
  color: var(--o-color-text-muted);
}
:deep(.register__note) {
  font-size: var(--o-text-sm);
  color: var(--o-color-text-muted);
}
:deep(.register__amounts) {
  display: inline-flex;
  flex-direction: column;
  align-items: flex-end;
}
</style>
