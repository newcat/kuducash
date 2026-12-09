<script setup lang="ts">
import { Ellipsis } from '@lucide/vue'
import { computed, h, nextTick, onBeforeUnmount, ref, toRef, watch, type VNode } from 'vue'
import { useI18n } from 'vue-i18n'
import { onBeforeRouteLeave, useRouter } from 'vue-router'
import type {
  AccountDto,
  RegisterQueryDto,
  ReconcileQueryDto,
  ReconcileRowDto,
  RegisterEntryDto,
  SignModeDto,
} from '@/api/generated/types'
import { useClient } from '@/api'
import { OcashError } from '@/api/errors'
import { presentError } from '@/api/present'
import { useAllAccounts, useAllCommodities, useBookOverview, useOcashMutation } from '@/api/queries'
import { useCommandRegistry } from '@/commands/registry'
import { showUndoToast } from '@/commands/undo'
import OButton from '@/design-system/components/OButton.vue'
import OCheckbox from '@/design-system/components/OCheckbox.vue'
import ODate from '@/design-system/components/ODate.vue'
import OEmptyState from '@/design-system/components/OEmptyState.vue'
import OField from '@/design-system/components/OField.vue'
import OIconButton from '@/design-system/components/OIconButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OMenu from '@/design-system/components/OMenu.vue'
import OSkeleton from '@/design-system/components/OSkeleton.vue'
import OSwitch from '@/design-system/components/OSwitch.vue'
import OTable from '@/design-system/components/OTable.vue'
import OTextInput from '@/design-system/components/OTextInput.vue'
import OTooltip from '@/design-system/components/OTooltip.vue'
import type { MenuItem } from '@/design-system/components/menu'
import type { OColumn } from '@/design-system/components/table'
import { useToast } from '@/design-system/components/toast'
import { fromDto, type EntryFormState, type EntrySnapshot } from '@/features/register/entry-form'
import { defaultDirection } from '@/features/register/entry-options'
import EntryRow from '@/features/register/EntryRow.vue'
import {
  amountTone,
  categoryCell,
  directionsFor,
  registerColumns,
} from '@/features/register/present'
import { useEntry } from '@/features/register/use-entry'
import RegisterAmount from '@/features/register/RegisterAmount.vue'
import { useFormat } from '@/i18n/context'
import { commodityView, type CommodityView } from '@/i18n/format/commodity'
import { formatDate } from '@/i18n/format/date'
import { parseAmount } from '@/i18n/parse/amount'
import ViewHeader from '@/shell/ViewHeader.vue'
import { useDraftsStore } from '@/stores/drafts'
import { usePrefsStore } from '@/stores/prefs'
import { useRegisterSession } from '@/stores/register-session'
import { useShellStore } from '@/stores/shell'
import { reconcileCommands, type ReconcileOps } from './commands'
import { useReconcileDialog } from './dialog'
import { canReconcile } from './present'
import { useReconcilePages, useReconcileSummary, useRefreshReconcile } from './queries'
import AdjustmentDialog from './AdjustmentDialog.vue'
import ReconcileSummaryBar from './ReconcileSummaryBar.vue'
import StopDialog from './StopDialog.vue'

/**
 * The reconcile view (FEAT-RECONCILE 4, 6): the statement's summary, the open transactions
 * up to the statement date with their ticks, and Finish, Finish later and Stop.
 */
const props = defineProps<{ account: AccountDto }>()
const i18n = useI18n()
const { t } = i18n
const client = useClient()
const router = useRouter()
const ctx = useFormat()
const prefs = usePrefsStore()
const shell = useShellStore()
const dialog = useReconcileDialog()
const toast = useToast()
const refresh = useRefreshReconcile()
const accounts = useAllAccounts()
const commodities = useAllCommodities()

const id = computed(() => props.account.id)
const registerPath = computed(() => `/accounts/${id.value}`)
const expert = computed(() => prefs.prefs.expert)
const sign = computed<SignModeDto>(() => (expert.value ? 'expert' : 'plain'))
const pending = computed(() => props.account.pending_statement)
const byId = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
const viewOf = (commodity: string): CommodityView => {
  const c = (commodities.data.value ?? []).find((x) => x.id === commodity)
  return c ? commodityView(c) : { kind: 'currency', code: '', scale: 2 }
}
const own = computed(() => viewOf(props.account.commodity))

// --- Leaving (decision 11) ---
/** Set once the view is on its way out: its queries stop, so errors don't repeat. */
const leaving = ref(false)
const translate = (k: string, p?: Record<string, unknown>) => t(k, p ?? {})
const message = (e: unknown) => presentError(e as OcashError, translate, (k) => i18n.te(k)).message
/** Finished or stopped elsewhere: back to the register with the error's toast, once. */
function leaveWith(e: unknown) {
  if (leaving.value) return
  leaving.value = true
  toast.show({ text: message(e) })
  void router.replace(registerPath.value)
}
const noPending = (e: unknown) => e instanceof OcashError && e.code === 'reconcile.no_pending'

// --- The statement: opened, resumed or gone ---
watch(
  [pending, () => commodities.data.value],
  ([now], [before]) => {
    if (leaving.value || commodities.data.value === undefined) return
    const c = commodities.data.value.find((x) => x.id === props.account.commodity)
    if (!canReconcile(props.account, c)) {
      leaving.value = true
      void router.replace(registerPath.value)
    } else if (now === null && before !== null && before !== undefined) {
      leaveWith(new OcashError('reconcile.no_pending'))
    } else if (now === null && dialog.account === null) {
      dialog.open(id.value)
    }
  },
  { immediate: true },
)
/** Cancel in the dialog without a statement goes back to the register. */
watch(
  () => dialog.account,
  async (open) => {
    if (open !== null) return
    await nextTick()
    if (pending.value === null && !leaving.value) {
      leaving.value = true
      void router.replace(registerPath.value)
    }
  },
)

// --- Queries ---
const includeLater = ref(false)
const text = ref('')
const active = computed(() => pending.value !== null && !leaving.value)
const query = computed<ReconcileQueryDto>(() => {
  const trimmed = text.value.trim()
  const amount = trimmed === '' ? null : parseAmount(trimmed, ctx.value.formats, own.value)
  return {
    account: id.value,
    sign: sign.value,
    include_later: includeLater.value,
    text: trimmed === '' ? null : trimmed,
    amount: amount?.ok ? amount.value : null,
  }
})
const summary = useReconcileSummary(id, includeLater, active)
const list = useReconcilePages(query, active)
watch(
  () => [summary.error.value, list.error.value] as const,
  ([a, b]) => {
    const e = [a, b].find(noPending)
    if (e) leaveWith(e)
  },
)
const balanced = computed(() => summary.data.value?.balanced === true)

// --- Rows ---
type DisplayRow = { kind: 'row'; row: ReconcileRowDto } | { kind: 'divider' }
const DIVIDER = '__later'
const rows = computed<(DisplayRow | null)[]>(() => {
  const out: (DisplayRow | null)[] = []
  let previous: ReconcileRowDto | null | undefined = undefined
  for (const r of list.rows.value) {
    // The divider goes before the first later row (later rows come last, decision 6).
    if (r?.later === true && (previous === undefined || previous?.later === false)) {
      out.push({ kind: 'divider' })
    }
    out.push(r === null ? null : { kind: 'row', row: r })
    previous = r
  }
  return out
})
const keyOf = (d: DisplayRow) => (d.kind === 'divider' ? DIVIDER : d.row.entry.transaction.id)

// --- Ticks (decision 14) ---
/** Ticks on their way to the core: shown at once, dropped once the rows refresh (P6). */
const overrides = ref<ReadonlyMap<string, boolean>>(new Map())
const tickedOf = (r: ReconcileRowDto) => overrides.value.get(r.entry.transaction.id) ?? r.ticked
function override(ids: readonly string[], value: boolean | null) {
  const next = new Map(overrides.value)
  for (const x of ids) {
    if (value === null) next.delete(x)
    else next.set(x, value)
  }
  overrides.value = next
}
const rowError = ref<string | null>(null)
function report(e: unknown) {
  if (noPending(e)) leaveWith(e)
  else rowError.value = message(e)
}
const clearedM = useOcashMutation({
  mutationFn: (v: { transactions: string[]; cleared: boolean }) =>
    client.call('set_cleared', { account: id.value, ...v }),
})
async function setTicks(ids: string[], cleared: boolean) {
  if (ids.length === 0) return
  rowError.value = null
  override(ids, cleared)
  try {
    await clearedM.mutateAsync({ transactions: ids, cleared })
    await refresh()
  } catch (e) {
    report(e)
    // A refused tick may mean the book changed elsewhere (finished in another tab): show
    // it as it is now; a refetch that finds no statement goes back to the register.
    if (!leaving.value) await refresh()
  } finally {
    override(ids, null)
  }
}
const toggle = (r: ReconcileRowDto) => setTicks([r.entry.transaction.id], !tickedOf(r))
/**
 * No tick on its way and the summary current: only then do Finish and the adjustment act on
 * what the user sees (final review: an untick still in flight mustn't be reconciled).
 */
const settled = computed(
  () => overrides.value.size === 0 && !clearedM.isPending.value && !summary.isFetching.value,
)
const canFinish = computed(() => balanced.value && settled.value)

/** Every row the list shows now, filter included, not only the loaded pages (§4.6). */
async function shownRows(): Promise<ReconcileRowDto[]> {
  const all: ReconcileRowDto[] = []
  for (;;) {
    const page = await client.call('reconcile_page', {
      query: query.value,
      offset: all.length,
      limit: 500,
    })
    all.push(...page.rows)
    if (page.rows.length === 0 || all.length >= page.matched) return all
  }
}
async function tickAllShown(cleared: boolean) {
  try {
    const shown = await shownRows()
    await setTicks(
      shown.filter((r) => tickedOf(r) !== cleared).map((r) => r.entry.transaction.id),
      cleared,
    )
  } catch (e) {
    report(e)
  }
}

// --- Finish, later, stop (§6) ---
const finishM = useOcashMutation({
  mutationFn: () =>
    client.call('finish_reconciliation', {
      account: id.value,
      include_later: includeLater.value,
    }),
})
const stopM = useOcashMutation({
  mutationFn: () => client.call('stop_reconciliation', { account: id.value }),
})
const statementDate = computed(() => {
  const d = summary.data.value?.statement.date ?? pending.value?.date
  return d === undefined ? '' : formatDate(d, ctx.value, 'medium')
})
/** Leaves for the register after `run`, with an Undo toast saying `done`. */
async function conclude(run: () => Promise<unknown>, done: string) {
  rowError.value = null
  leaving.value = true
  try {
    await run()
  } catch (e) {
    leaving.value = false
    report(e)
    return
  }
  await router.push(registerPath.value)
  await refresh()
  showUndoToast(done)
}
async function finish() {
  if (!canFinish.value || finishM.isPending.value) return
  await conclude(
    () => finishM.mutateAsync(),
    t('reconcile.toast.finished', { account: props.account.name, date: statementDate.value }),
  )
}
const stopOpen = ref(false)
async function stop() {
  await conclude(
    () => stopM.mutateAsync(),
    t('reconcile.toast.stopped', { account: props.account.name }),
  )
  stopOpen.value = false
}
async function later() {
  leaving.value = true
  await router.push(registerPath.value)
}
const adjusting = ref(false)
async function adjusted() {
  adjusting.value = false
  await refresh()
}

// --- Adding and editing (§5.1, §5.2) ---
const tableBox = ref<HTMLElement | null>(null)
const session = useRegisterSession()
const drafts = useDraftsStore()
const overview = useBookOverview()
const viewPath = computed(() => `${registerPath.value}/reconcile`)
const commodityById = computed(() => new Map((commodities.data.value ?? []).map((c) => [c.id, c])))
const commodityOf = (account: string) => {
  const a = byId.value.get(account)
  return a === undefined ? undefined : commodityById.value.get(a.commodity)
}
const entryCurrency = computed(() => {
  const c = commodityById.value.get(props.account.commodity)
  if (c?.is_currency) return c
  const dc = overview.data.value?.settings.default_currency
  return dc === undefined ? undefined : commodityById.value.get(dc)
})
/** The register's query for this account: the entry row only needs its scope and signs. */
const entryQuery = computed<RegisterQueryDto>(() => ({
  scope: { account: id.value, include_subaccounts: false },
  order: 'oldest_first',
  sign: sign.value,
  filter: null,
}))
const entryColumns = computed(() =>
  registerColumns({
    expert: expert.value,
    security: false,
    category: false,
    numbers: false,
    subaccounts: false,
    mixed: true,
  }),
)
// `N` (the shell's transaction.new) starts an entry in this account's view.
watch(
  id,
  (a) => {
    session.shown(a)
  },
  { immediate: true },
)
const adding = ref(false)
const entryRow = ref<{
  focus: () => Promise<void>
  dirty: () => boolean
  snapshot: () => EntrySnapshot
  restore: (s: EntrySnapshot) => void
} | null>(null)
async function add() {
  if (adding.value) {
    await entryRow.value?.focus()
    return
  }
  adding.value = true
  await nextTick()
  await entryRow.value?.focus()
}
watch(
  () => session.pendingNew,
  (asked) => {
    if (asked && session.takeNew()) void add()
  },
  { immediate: true },
)
/** A new entry left unfinished is kept as a draft, like the register's (UX-APP-SHELL 4.6). */
const entryDraftRoute = computed(() => `${viewPath.value}?entry=new`)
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
if (isEntryDraft(drafts.get(entryDraftRoute.value)?.data)) adding.value = true
watch(entryRow, (row) => {
  const d = drafts.get(entryDraftRoute.value)?.data
  if (row === null || !isEntryDraft(d)) return
  row.restore(d)
  drafts.discard(entryDraftRoute.value)
})

/** The edit row's state lives here, so the virtualiser may unmount the row without loss. */
const editEntry = useEntry({
  register: toRef(props, 'account'),
  query: entryQuery,
  sign,
  commodityOf,
  commodity: (c) => commodityById.value.get(c),
  currency: entryCurrency,
})
const editing = ref<string | null>(null)
const editRow = ref<{ focus: () => Promise<void>; hasFocus: () => boolean } | null>(null)
interface EditDraft {
  kind: 'edit'
  transactionId: string
  initial: EntryFormState
  form: EntryFormState
}
const isEditDraft = (d: unknown): d is EditDraft =>
  typeof d === 'object' && d !== null && (d as { kind?: unknown }).kind === 'edit'
function closeEdit() {
  const back = editRow.value?.hasFocus() ?? false
  editing.value = null
  editEntry.start()
  if (back)
    void nextTick(() => tableBox.value?.querySelector<HTMLElement>('[role="grid"]')?.focus())
}
/** Leaving the edit row (FEAT-REGISTER 10.3): a valid change saves; otherwise it's a draft. */
async function leaveEdit(): Promise<'closed' | 'draft'> {
  if (editing.value === null) return 'closed'
  if (!editEntry.dirty.value) {
    drafts.discard(viewPath.value)
    closeEdit()
    return 'closed'
  }
  if ((await editEntry.save()) === 'saved') {
    drafts.discard(viewPath.value)
    closeEdit()
    return 'closed'
  }
  const data: EditDraft = {
    kind: 'edit',
    transactionId: editing.value,
    initial: editEntry.initial.value,
    form: editEntry.form.value,
  }
  drafts.put({ route: viewPath.value, accountId: id.value, accountName: props.account.name, data })
  return 'draft'
}
async function startEdit(r: ReconcileRowDto) {
  const txn = r.entry.transaction.id
  if (editing.value === txn) return
  if ((await leaveEdit()) === 'draft') return
  try {
    const view = await client.call('entry_form', {
      transaction: txn,
      account: id.value,
      sign: sign.value,
    })
    const form = fromDto(view.form, { defaultDirection: defaultDirection(props.account) })
    editEntry.load(form, { reconciled: view.reconciled, stored: r.entry.transaction })
    editing.value = txn
  } catch (e) {
    report(e)
    return
  }
  await nextTick()
  await editRow.value?.focus()
}
/** Saved: the edit row closes; the list and summary refetch with the save. */
function savedEdit() {
  drafts.discard(viewPath.value)
  closeEdit()
}
/** Esc (FEAT-REGISTER 10.2): back to the stored values; Undo in the toast brings the edit back. */
function cancelEdit() {
  const txn = editing.value
  const kept = { initial: editEntry.initial.value, form: editEntry.form.value }
  const changed = editEntry.dirty.value
  drafts.discard(viewPath.value)
  closeEdit()
  if (txn === null || !changed) return
  toast.show({
    text: t('register.toast.discarded'),
    action: {
      label: t('command.history.undo'),
      run: async () => {
        if ((await leaveEdit()) === 'draft') return
        editEntry.load(kept.initial, { form: kept.form })
        editing.value = txn
        await nextTick()
        await editRow.value?.focus()
      },
    },
  })
}
function onActivate(d: DisplayRow) {
  if (d.kind === 'row') void startEdit(d.row)
}
// Coming back shows a kept edit again (FEAT-REGISTER 10.3).
const keptEdit = drafts.get(viewPath.value)?.data
if (isEditDraft(keptEdit)) {
  editEntry.load(keptEdit.initial, { form: keptEdit.form, attempted: true })
  editing.value = keptEdit.transactionId
}
// Leaving never waits on the user: it saves, or keeps the draft.
onBeforeRouteLeave(async () => {
  keepEntryDraft()
  await leaveEdit()
})

// --- Focus and commands (§8) ---
const selectedKey = ref<string | null>(null)
function focusedRow(): ReconcileRowDto | null {
  const el = document.activeElement
  const onGrid = el instanceof HTMLElement && el.getAttribute('role') === 'grid'
  if (!shell.paletteOpen && !(onGrid && tableBox.value?.contains(el) === true)) return null
  // Before any selection the grid's active cell is on its first row (OTable).
  const d =
    selectedKey.value === null
      ? rows.value.find((x) => x?.kind === 'row')
      : rows.value.find((x) => x !== null && keyOf(x) === selectedKey.value)
  return d?.kind === 'row' ? d.row : null
}
const ops: ReconcileOps = {
  toggle,
  tickAll: () => tickAllShown(true),
  untickAll: () => tickAllShown(false),
  editStatement: () => {
    dialog.open(id.value)
  },
  adjust: () => {
    adjusting.value = true
  },
  finish,
  later,
  stop: () => {
    stopOpen.value = true
  },
  balanced: () => balanced.value,
  settled: () => settled.value,
  focusedRow,
  ticked: tickedOf,
}
const registry = useCommandRegistry()
onBeforeUnmount(registry.register(reconcileCommands(ops)))

/** A click on a row ticks it, through the row's own tick box (§4.5). */
function onRowClick(e: MouseEvent) {
  const target = e.target instanceof Element ? e.target : null
  if (!target || target.closest('button, input, label, .o-table__editor') !== null) return
  const row = target.closest('[role="row"]')
  row?.querySelector<HTMLButtonElement>('button[role="checkbox"]')?.click()
}

// --- Columns (§4.4, §7.1) ---
const directions = computed(() => directionsFor(props.account))
const scope = computed(() => new Set([id.value]))
function amountOf(e: RegisterEntryDto, side: 'amount' | 'debit' | 'credit'): VNode | string {
  const m = e.amounts[0]
  if (!m) return ''
  const negative = m.amount.startsWith('-')
  if (side !== 'amount' && (side === 'credit') !== negative) return ''
  return h(RegisterAmount, {
    value: m.amount,
    commodity: viewOf(m.commodity),
    sign: side === 'amount' ? 'always' : 'never',
    ...(side === 'amount'
      ? {
          direction: t(negative ? directions.value.minus : directions.value.plus),
          tinted: amountTone(props.account, m.amount) === 'positive',
        }
      : {}),
  })
}
const rowOnly =
  (cell: (r: ReconcileRowDto) => VNode | string) =>
  (d: DisplayRow): VNode | string =>
    d.kind === 'row' ? cell(d.row) : ''
const columns = computed<OColumn<DisplayRow>[]>(() => {
  const amountCols: OColumn<DisplayRow>[] = expert.value
    ? [
        {
          id: 'debit',
          header: t('register.column.debit.expert'),
          numeric: true,
          minWidth: 'calc(var(--o-space-9) * 1.75)',
          cell: rowOnly((r) => amountOf(r.entry, 'debit')),
        },
        {
          id: 'credit',
          header: t('register.column.credit.expert'),
          numeric: true,
          minWidth: 'calc(var(--o-space-9) * 1.75)',
          cell: rowOnly((r) => amountOf(r.entry, 'credit')),
        },
      ]
    : [
        {
          id: 'amount',
          header: t('register.column.amount', {
            currency: own.value.kind === 'currency' ? own.value.code : own.value.symbol,
          }),
          numeric: true,
          minWidth: 'calc(var(--o-space-9) * 1.75)',
          cell: rowOnly((r) => amountOf(r.entry, 'amount')),
        },
      ]
  return [
    {
      id: 'tick',
      header: t('reconcile.column.tick'),
      // Wide enough for the header in German ("Abgehakt", NFR-I18N-AC16).
      width: 'calc(var(--o-space-9) * 1.5)',
      cell: rowOnly((r) =>
        h(OCheckbox, {
          label: r.entry.transaction.description,
          labelHidden: true,
          modelValue: tickedOf(r),
          'onUpdate:modelValue': () => void toggle(r),
        }),
      ),
    },
    {
      id: 'date',
      header: t('register.column.date'),
      minWidth: 'calc(var(--o-space-9) * 1.5)',
      cell: rowOnly((r) => h(ODate, { value: r.entry.transaction.post_date })),
    },
    {
      id: 'description',
      header: t('register.column.description'),
      minWidth: 'calc(var(--o-space-9) * 2.5)',
      cell: rowOnly((r) => r.entry.transaction.description),
    },
    {
      id: 'category',
      header: t('register.column.category'),
      minWidth: 'calc(var(--o-space-9) * 2.5)',
      cell: rowOnly(
        (r) => categoryCell(r.entry, scope.value, byId.value, expert.value, translate).text,
      ),
    },
    ...amountCols,
  ]
})

const menuItems = computed<MenuItem[]>(() => [
  { id: 'edit', label: t('reconcile.edit_statement'), run: ops.editStatement },
  { id: 'later', label: t('reconcile.finish_later'), run: () => void later() },
  { separator: true },
  { id: 'stop', label: t('reconcile.stop'), run: ops.stop },
])
const title = computed(() => t('reconcile.heading', { account: props.account.name }))
const finishReason = `reconcile-finish-reason-${Math.random().toString(36).slice(2)}`
</script>

<template>
  <div class="reconcile">
    <ViewHeader :title="title">
      <template #primary>
        <OButton @click="later">{{ t('reconcile.finish_later') }}</OButton>
        <OTooltip v-if="!canFinish" :text="t('reconcile.finish_disabled')">
          <span class="reconcile__finish" tabindex="0">
            <OButton variant="primary" disabled :aria-describedby="finishReason">
              {{ t('reconcile.finish') }}
            </OButton>
          </span>
        </OTooltip>
        <OButton v-else variant="primary" :pending="finishM.isPending.value" @click="finish">
          {{ t('reconcile.finish') }}
        </OButton>
        <span :id="finishReason" class="o-visually-hidden">{{
          t('reconcile.finish_disabled')
        }}</span>
      </template>
      <template #menu>
        <OMenu :items="menuItems" :label="t('register.menu.more')">
          <template #trigger>
            <OIconButton :label="t('register.menu.more')" :icon="Ellipsis" />
          </template>
        </OMenu>
      </template>
    </ViewHeader>
    <p v-if="statementDate" class="reconcile__subtitle">
      {{ t('reconcile.subtitle', { date: statementDate }) }}
    </p>
    <ReconcileSummaryBar
      v-if="summary.data.value"
      :summary="summary.data.value"
      :commodity="own"
      :busy="!settled"
      @adjust="ops.adjust"
    />
    <OSkeleton v-else-if="active && !summary.isError.value" :rows="1" />
    <div class="reconcile__toolbar">
      <OField :label="t('reconcile.filter')" hide-label>
        <OTextInput v-model="text" type="search" :placeholder="t('reconcile.filter')" />
      </OField>
      <OSwitch v-model="includeLater" :label="t('reconcile.later')" />
      <span class="reconcile__tools">
        <OButton @click="add">{{ t('reconcile.add') }}</OButton>
        <OButton @click="ops.tickAll">{{ t('reconcile.tick_all') }}</OButton>
        <OButton @click="ops.untickAll">{{ t('reconcile.untick_all') }}</OButton>
      </span>
    </div>
    <EntryRow
      v-if="adding"
      ref="entryRow"
      cleared
      :columns="entryColumns"
      layout="stacked"
      :register="account"
      :accounts="accounts.data.value ?? []"
      :scope="scope"
      :query="entryQuery"
      :sign="sign"
      :show-number="expert"
      :expert="expert"
      :language="prefs.language"
      :commodity-of="commodityOf"
      :currency="entryCurrency"
      :currencies="commodities.data.value ?? []"
      :quick-fill="prefs.prefs.quickFill"
      @discarded="adding = false"
    />
    <OInlineMessage v-if="rowError" tone="danger">{{ rowError }}</OInlineMessage>
    <OInlineMessage v-if="(list.isError.value || summary.isError.value) && !leaving" tone="danger">
      {{ t('reconcile.error') }}
      <template #action>
        <OButton
          @click="
            () => {
              void list.refetch()
              void summary.refetch()
            }
          "
          >{{ t('shell.fatal.retry') }}</OButton
        >
      </template>
    </OInlineMessage>
    <OSkeleton v-if="list.isPending.value" :rows="8" />
    <OEmptyState
      v-else-if="active && list.total.value === 0 && !list.isError.value"
      :title="t('reconcile.empty.title')"
      :text="t('reconcile.empty.text')"
    >
      <template #actions>
        <OButton variant="primary" @click="add">{{ t('register.entry.add') }}</OButton>
      </template>
    </OEmptyState>
    <OEmptyState
      v-else-if="active && list.matched.value === 0 && text !== '' && !list.isError.value"
      :title="t('register.filter.no_results')"
      text=""
    >
      <template #actions>
        <OButton @click="text = ''">{{ t('command.register.clear_filters') }}</OButton>
      </template>
    </OEmptyState>
    <div
      v-else-if="list.matched.value > 0"
      ref="tableBox"
      class="reconcile__table"
      @click="onRowClick"
    >
      <OTable
        :rows="rows"
        :columns="columns"
        :row-key="keyOf"
        :label="t('reconcile.label', { account: account.name })"
        :selected="selectedKey"
        :divider="(d: DisplayRow) => (d.kind === 'divider' ? t('reconcile.divider') : null)"
        :editing="editing"
        @select="(k: string) => (selectedKey = k === DIVIDER ? selectedKey : k)"
        @activate="onActivate"
        @range="list.setRange"
      >
        <template #editor>
          <EntryRow
            ref="editRow"
            mode="edit"
            :columns="entryColumns"
            layout="stacked"
            :entry="editEntry"
            :register="account"
            :accounts="accounts.data.value ?? []"
            :scope="scope"
            :query="entryQuery"
            :sign="sign"
            :show-number="expert"
            :expert="expert"
            :language="prefs.language"
            :commodity-of="commodityOf"
            :currency="entryCurrency"
            :currencies="commodities.data.value ?? []"
            :quick-fill="prefs.prefs.quickFill"
            @saved="savedEdit"
            @cancel="cancelEdit"
          />
        </template>
      </OTable>
    </div>
    <AdjustmentDialog
      v-if="adjusting && summary.data.value"
      :account="account"
      :summary="summary.data.value"
      :commodity="own"
      :include-later="includeLater"
      @close="adjusting = false"
      @saved="adjusted"
      @stale="summary.refetch()"
    />
    <StopDialog v-model:open="stopOpen" :pending="stopM.isPending.value" @stop="stop" />
  </div>
</template>

<style scoped>
.reconcile {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-4);
  block-size: 100%;
  min-block-size: 0;
  /* A short window (200 % zoom) scrolls the whole view rather than squeeze the list to
     nothing under the summary and the toolbar (UX-PRINCIPLES-AC10), as the register does. */
  overflow-y: auto;
}
.reconcile__subtitle {
  margin: calc(var(--o-space-4) * -1) 0 0;
  color: var(--o-color-text-muted);
}
.reconcile__toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--o-space-4);
}
.reconcile__tools {
  display: inline-flex;
  gap: var(--o-space-3);
  margin-inline-start: auto;
}
.reconcile__finish {
  display: inline-flex;
}
.reconcile__table {
  flex: 1;
  /* The header and a few rows always show. */
  min-block-size: calc(var(--o-row-height) * 6);
}
</style>
