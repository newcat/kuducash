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
import OBadge from '@/design-system/components/OBadge.vue'
import OButton from '@/design-system/components/OButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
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
  })
const editing = computed(() => props.mode === 'edit')
const connection = useConnectionStore()
/** Disconnected: a new entry can't start; an open edit stays as it is (§12.3, decision 13). */
const paused = computed(() => connection.readOnly && !editing.value)
const fields = ref<{ focusDescription: () => void; focusAmount: () => void } | null>(null)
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
  lastLine.value = el?.dataset.line ?? null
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
  else entry.discard()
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
    role="group"
    :aria-label="t(editing ? 'register.entry.edit_label' : 'register.entry.label')"
    data-entry-editor
    @keydown="onKeydown"
    @focusin="onFocusin"
  >
    <fieldset class="entry-row__body" :disabled="paused">
      <OBadge v-if="draft" tone="warning">{{ t('drafts.badge') }}</OBadge>
      <OInlineMessage v-if="draft && blocked" tone="warning">
        {{ t('register.entry.draft.blocked') }}
        <template #action>
          <OButton @click="emit('goToDraft')">{{ t('register.entry.draft.go_to') }}</OButton>
          <OButton @click="emit('discardDraft')">{{ t('register.entry.draft.discard') }}</OButton>
        </template>
      </OInlineMessage>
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
        @pick="onPick"
        @split="split"
        @create-category="(a, n) => onCreateCategory(a, n, null)"
        @edit="(apply) => (entry.form.value = apply(entry.form.value))"
      />
      <SplitEditor
        v-if="entry.splitting.value === 'plain'"
        ref="splitEditor"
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
        @edit="(apply) => (entry.form.value = apply(entry.form.value))"
        @create-category="onCreateCategory"
      />
      <ExpertSplitEditor
        v-else-if="entry.splitting.value === 'expert' && entry.expertState.value"
        :state="entry.expertState.value"
        :accounts="accounts"
        :language="language"
        :commodity-of="commodityOf"
        :currencies="currencies"
        @edit="
          (apply) => {
            if (entry.expertState.value) entry.expertState.value = apply(entry.expertState.value)
          }
        "
      />
      <OInlineMessage v-if="entry.reconciledWarning.value" tone="warning">{{
        t('register.entry.reconciled_warning')
      }}</OInlineMessage>
      <OButton variant="secondary" :pending="entry.saving.value" @click="save">{{
        t('register.entry.save')
      }}</OButton>
      <OInlineMessage v-if="coreMessage" tone="danger">{{ coreMessage }}</OInlineMessage>
    </fieldset>
  </section>
</template>

<style scoped>
.entry-row {
  padding: var(--o-space-3);
  margin-block: var(--o-space-3);
  border: 1px solid var(--o-color-border-subtle);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface-raised);
}
.entry-row__body {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: var(--o-space-3);
  min-inline-size: 0;
  padding: 0;
  margin: 0;
  border: 0;
}
</style>
