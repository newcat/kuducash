<script setup lang="ts">
import { computed, nextTick, onMounted, ref, toRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type {
  AccountDto,
  CommodityDto,
  RegisterQueryDto,
  SignModeDto,
  TransactionEditDto,
} from '@/api/generated/types'
import { presentError } from '@/api/present'
import KBadge from '@/design-system/components/KBadge.vue'
import KButton from '@/design-system/components/KButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import { handledByOpenList } from '@/design-system/components/menu'
import type { UiLanguage } from '@/i18n/locale'
import { useAccountDialogs } from '@/features/accounts/dialogs'
import { useConnectionStore } from '@/stores/connection'
import { useRegisterSession } from '@/stores/register-session'
import EntryFields from './EntryFields.vue'
import ExpertSplitEditor from './ExpertSplitEditor.vue'
import SplitEditor from './SplitEditor.vue'
import type { EntryFormState, EntrySnapshot } from './entry-form'
import type { CreateCategory } from './entry-options'
import { entryGrid, type EntryLayout } from './entry-layout'
import type { ColumnId } from './present'
import { useEntry, type Entry } from './use-entry'

/**
 * The entry row (FEAT-REGISTER 5; M7b plan decision 9): a form region outside the grid. The
 * same row edits a transaction in place (§10.2), with its state held by the register so it
 * outlives the virtualised row it is shown in.
 */
const props = defineProps<{
  register: AccountDto
  accounts: readonly AccountDto[]
  scope: ReadonlySet<string>
  query: RegisterQueryDto
  sign: SignModeDto
  showNumber: boolean
  expert: boolean
  language: UiLanguage
  commodityOf: (account: string) => CommodityDto | undefined
  currency: CommodityDto | undefined
  currencies: readonly CommodityDto[]
  quickFill: boolean
  /** The state to show, for an edit row; the entry row makes its own. */
  entry?: Entry
  mode?: 'new' | 'edit'
  /** This edit row is the register's draft (§10.3). */
  draft?: boolean
  /** Another edit or entry was started while this draft exists (§10.4). */
  blocked?: boolean
  /** A draft elsewhere in this register stops a new entry (§10.4). */
  locked?: boolean
  /** The register's columns, which the fields line up with (§5.10). */
  columns: readonly ColumnId[]
  /** A new transaction is saved ticked (the reconcile view's entry row, FEAT-RECONCILE 5.1). */
  cleared?: boolean
  /** In the columns, or wrapping with labels where there are none to align with (§5.10). */
  layout: EntryLayout
}>()
const emit = defineEmits<{
  /** An edit was saved. */
  saved: [commit: TransactionEditDto | null]
  /** Esc in an edit row: the register reverts and closes it. */
  cancel: []
  goToDraft: []
  discardDraft: []
  /** A new entry was started while a draft exists. */
  locked: []
  /** Esc in a new entry row discarded its text (the reconcile view then hides the row). */
  discarded: []
}>()
const i18n = useI18n()
const { t } = i18n
const session = useRegisterSession()

const entry =
  props.entry ??
  useEntry({
    register: toRef(props, 'register'),
    query: toRef(props, 'query'),
    sign: toRef(props, 'sign'),
    commodityOf: (a) => props.commodityOf(a),
    commodity: (id) => props.currencies.find((c) => c.id === id),
    currency: toRef(props, 'currency'),
    cleared: computed(() => props.cleared),
  })
const editing = computed(() => props.mode === 'edit')
const connection = useConnectionStore()
/** Disconnected: a new entry can't start; an open edit stays as it is (§12.3, decision 13). */
const paused = computed(() => connection.readOnly && !editing.value)
const fields = ref<{ focusDescription: () => void; focusAmount: () => void } | null>(null)
const grid = computed(() => entryGrid(props.columns))
const root = ref<HTMLElement | null>(null)

async function focus() {
  if (props.locked) {
    emit('locked')
    return
  }
  await nextTick()
  fields.value?.focusDescription()
}

async function save() {
  const r = await entry.save()
  if (r !== 'saved') return
  if (editing.value) emit('saved', entry.lastCommit.value)
  else await focus()
}
const splitEditor = ref<{
  focusLine: (key: string, part: 'category' | 'amount') => Promise<void>
  focusedLine: () => string | null
  remove: (key: string) => void
} | null>(null)
/** The split line that last held focus, for the palette's Remove line. */
const lastLine = ref<string | null>(null)
function onFocusin(e: FocusEvent) {
  if (props.locked && !(e.relatedTarget instanceof Node && root.value?.contains(e.relatedTarget)))
    emit('locked')
  const el = e.target instanceof Element ? e.target.closest<HTMLElement>('[data-line]') : null
  // This account's own line (§7.2) holds only its memo: it can't be removed.
  const line = el?.dataset.line ?? null
  lastLine.value = line === 'own' ? null : line
}

async function split() {
  entry.openSplit()
  await nextTick()
  if (entry.splitting.value === 'plain') {
    const first = entry.form.value.lines[0]
    if (first) await splitEditor.value?.focusLine(first.key, 'category')
  } else {
    root.value?.querySelector<HTMLInputElement>('[data-line] input')?.focus()
  }
}
function removeLine() {
  const key = lastLine.value
  if (key !== null) splitEditor.value?.remove(key)
}

/**
 * Create category (§5.7): inline, or through the account dialog, which returns here. The
 * new category goes into the field that asked, and focus goes back to it.
 */
async function onCreateCategory(action: CreateCategory, name: string, line: string | null) {
  const id =
    action === 'inline'
      ? await entry.createCategory(name, entry.directionOf(line))
      : await useAccountDialogs().openAddForEntry({ category: true, name })
  if (id !== null) entry.setCategory(line, id)
  // After the dialog has closed and handed focus back to wherever it came from.
  await new Promise((r) => setTimeout(r, 0))
  if (line === null)
    root.value?.querySelector<HTMLInputElement>('[data-field="category"] input')?.focus()
  else await splitEditor.value?.focusLine(line, 'category')
}

async function onPick(description: string) {
  if (await entry.quickfill(description)) {
    await nextTick()
    fields.value?.focusAmount()
  }
}
/** Fills the entry row with a prepared form, e.g. a duplicate (§10.8); it saves on Enter. */
async function fill(f: EntryFormState) {
  entry.start()
  entry.form.value = f
  await focus()
}
function discard() {
  if (editing.value) emit('cancel')
  else {
    entry.discard()
    emit('discarded')
  }
}
/** Discard is offered on an edit row, or once something is typed into a new one (§5.10). */
const showDiscard = computed(() => editing.value || entry.dirty.value)

/** The fields of a register column, for the double click of §10.2. */
const FIELD: Partial<Record<ColumnId, string>> = {
  date: 'date',
  number: 'number',
  account: 'account',
  description: 'description',
  category: 'category',
  amount: 'amount',
  debit: 'amount',
  credit: 'amount',
  shares: 'amount',
}
/** The parts of a split line, for a double click on an expanded line (§2.7, §10.2). */
const PART: Partial<Record<ColumnId, string>> = {
  date: 'action',
  number: 'action',
  description: 'memo',
  category: 'category',
  amount: 'amount',
  value: 'amount',
  debit: 'debit',
  credit: 'credit',
}
/** Focuses a control inside `el`, selecting a text field's text to type over it. */
function focusIn(el: Element | null | undefined): boolean {
  const target = el?.querySelector<HTMLElement>(
    'input, [role="spinbutton"], [contenteditable="true"]',
  )
  if (!target) return false
  target.focus()
  if (target instanceof HTMLInputElement) target.select()
  return true
}
/**
 * Focuses the field of a register column (§10.2): the clicked line's in the split editor,
 * or the main line's. Anything without a field focuses Description.
 */
async function focusAt(column: string | null, line: number | null) {
  await nextTick()
  const at = root.value
  const id = column as ColumnId | null
  if (at && id !== null && line !== null) {
    const part = PART[id]
    // The plain editor always has this account's line; the expanded row shows it first
    // only when its memo isn't empty (§2.7, §7.2).
    const all = [...at.querySelectorAll('[data-line]')]
    const own = all.find((l) => l.getAttribute('data-line') === 'own')
    const others = all.filter((l) => l !== own)
    const lines = own && entry.form.value.memo !== '' ? [own, ...others] : others
    const target = own && lines[line] === own && part === 'memo' ? 'own-memo' : part
    if (target && focusIn(lines[line]?.querySelector(`[data-part="${target}"]`))) return
  }
  const field = id === null ? undefined : FIELD[id]
  if (at && field && focusIn(at.querySelector(`[data-field="${field}"]`))) return
  fields.value?.focusDescription()
}

/** Enter saves and Esc discards from any field, unless an open list took the key (§5.5). */
function onKeydown(e: KeyboardEvent) {
  if (e.defaultPrevented || handledByOpenList(e) || e.isComposing) return
  const target = e.target instanceof Element ? e.target : null
  const button = target?.closest('button')
  if (e.key === 'Enter' && !(button && button.getAttribute('role') !== 'radio')) {
    e.preventDefault()
    void save()
  } else if (e.key === 'Escape') {
    e.preventDefault()
    discard()
  }
}

const coreMessage = computed(() => {
  const err = entry.coreError.value
  // The split editor says what is left, with its own action (§7.4).
  if (entry.unassigned.value && entry.splitting.value === 'plain') return null
  return err === null
    ? null
    : presentError(
        err,
        (k, p) => t(k, p ?? {}),
        (k) => i18n.te(k),
      ).message
})

// `N` from elsewhere arrives here once the register is shown (M7b plan decision 12).
onMounted(() => {
  if (editing.value) return
  watch(
    () => session.pendingNew,
    (pending) => {
      if (pending && session.takeNew()) void focus()
    },
    { immediate: true },
  )
})

defineExpose({
  focus,
  focusAt,
  fill,
  save,
  discard,
  dirty: () => entry.dirty.value,
  /** What the row holds, to keep as a draft when the register is left (UX-APP-SHELL 4.6). */
  snapshot: (): EntrySnapshot => ({ form: entry.form.value, expert: entry.expertState.value }),
  /** Shows a kept draft again, without moving focus. */
  restore: (s: EntrySnapshot) => {
    entry.start()
    entry.form.value = s.form
    entry.expertState.value = s.expert
  },
  split,
  removeLine,
  canSplit: () => entry.splitting.value === null,
  /** The split line the palette's Remove line acts on, or null. */
  splitLine: () => (entry.splitting.value === 'plain' ? lastLine.value : null),
  /** Whether focus is in this row, where Enter and Esc are its own. */
  hasFocus: () => root.value?.contains(document.activeElement) ?? false,
})
</script>

<template>
  <section
    ref="root"
    class="entry-row"
    :class="[`entry-row--${layout}`, { 'entry-row--edit': editing }]"
    role="group"
    :aria-label="t(editing ? 'register.entry.edit_label' : 'register.entry.label')"
    data-entry-editor
    @keydown="onKeydown"
    @focusin="onFocusin"
  >
    <fieldset class="entry-row__body" :disabled="paused">
      <EntryFields
        ref="fields"
        :form="entry.form.value"
        :register="register"
        :accounts="accounts"
        :scope="scope"
        :show-number="showNumber"
        :expert="expert"
        :language="language"
        :errors="entry.errors.value"
        :warning="entry.warning.value"
        :commodity-of="commodityOf"
        :currency="entry.currency.value"
        :own-converted="entry.ownConverted.value"
        :needs-converted="entry.needsConverted"
        :quick-fill="quickFill"
        :splitting="entry.splitting.value"
        :paused-hint="paused ? t('register.entry.paused') : null"
        :layout="layout"
        :grid="grid"
        @pick="onPick"
        @split="split"
        @create-category="(a, n) => onCreateCategory(a, n, null)"
        @edit="(apply) => (entry.form.value = apply(entry.form.value))"
      />
      <SplitEditor
        v-if="entry.splitting.value === 'plain'"
        ref="splitEditor"
        class="entry-row__section"
        :form="entry.form.value"
        :register="register"
        :accounts="accounts"
        :expert="expert"
        :language="language"
        :errors="entry.errors.value"
        :commodity-of="commodityOf"
        :currency="entry.currency.value"
        :needs-converted="entry.needsConverted"
        :unassigned="entry.unassigned.value"
        :layout="layout"
        :grid="grid"
        @edit="(apply) => (entry.form.value = apply(entry.form.value))"
        @create-category="onCreateCategory"
      />
      <ExpertSplitEditor
        v-else-if="entry.splitting.value === 'expert' && entry.expertState.value"
        class="entry-row__section"
        :state="entry.expertState.value"
        :accounts="accounts"
        :language="language"
        :commodity-of="commodityOf"
        :currencies="currencies"
        :layout="layout"
        :grid="grid"
        @edit="
          (apply) => {
            if (entry.expertState.value) entry.expertState.value = apply(entry.expertState.value)
          }
        "
      />
      <div class="entry-row__section entry-row__footer">
        <div class="entry-row__messages">
          <KBadge v-if="draft" tone="warning">{{ t('drafts.badge') }}</KBadge>
          <KInlineMessage v-if="draft && blocked" tone="warning">
            {{ t('register.entry.draft.blocked') }}
            <template #action>
              <KButton @click="emit('goToDraft')">{{ t('register.entry.draft.go_to') }}</KButton>
              <KButton @click="emit('discardDraft')">{{
                t('register.entry.draft.discard')
              }}</KButton>
            </template>
          </KInlineMessage>
          <KInlineMessage v-if="entry.reconciledWarning.value" tone="warning">{{
            t('register.entry.reconciled_warning')
          }}</KInlineMessage>
          <KInlineMessage v-if="coreMessage" tone="danger">{{ coreMessage }}</KInlineMessage>
        </div>
        <div class="entry-row__actions">
          <KButton v-if="showDiscard" variant="ghost" @click="discard">{{
            t('register.entry.discard')
          }}</KButton>
          <KButton variant="secondary" :pending="entry.saving.value" @click="save">{{
            t('register.entry.save')
          }}</KButton>
        </div>
      </div>
    </fieldset>
  </section>
</template>

<style scoped>
.entry-row {
  margin-block: var(--k-space-3);
  border: 1px solid var(--k-color-border-subtle);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface-raised);
}
.entry-row--stacked {
  padding: var(--k-space-3);
}
/* In the columns: no inline padding, so the fields sit exactly in the table's columns; a
   scrollbar beside the table is matched with --entry-gutter (FEAT-REGISTER 5.10). */
.entry-row--columns {
  padding-block: var(--k-space-2);
  padding-inline: 0 var(--entry-gutter, 0);
}
/* An edit row is marked by the selected row's accent bar, not moved (§5.10). */
.entry-row--edit {
  margin-block: 0;
  border: 0;
  border-radius: 0;
}
.entry-row__body {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
  min-inline-size: 0;
  padding: 0;
  margin: 0;
  border: 0;
}
/* Split lines and the footer strip are set apart from the main lines (§5.10). */
.entry-row__section {
  padding-block-start: var(--k-space-3);
  border-block-start: 1px solid var(--k-color-border-subtle);
}
.entry-row__footer {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--k-space-3);
}
.entry-row--columns .entry-row__footer {
  padding-inline: var(--k-cell-padding-x);
}
.entry-row__messages {
  display: flex;
  flex: 1 1 auto;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--k-space-2);
  min-inline-size: 0;
}
.entry-row__actions {
  display: flex;
  gap: var(--k-space-2);
  margin-inline-start: auto;
}
/* In the columns the fields fill their cells; amounts end where the column's amounts do. */
.entry-row--columns :deep(.k-text-input),
.entry-row--columns :deep(.k-combobox),
.entry-row--columns :deep(.k-amount-input__box),
.entry-row--columns :deep(.k-date-input__field) {
  box-sizing: border-box;
  inline-size: 100%;
}
</style>
