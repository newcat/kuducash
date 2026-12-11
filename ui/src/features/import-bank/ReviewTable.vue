<script setup lang="ts">
import { useQueryClient } from '@tanstack/vue-query'
import { Check, CircleCheck, CirclePlus, Link2, SkipForward, TriangleAlert, X } from '@lucide/vue'
import { computed, h, nextTick, onBeforeUnmount, ref, toRef, watch, type VNode } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import type {
  AccountDto,
  CategoryLabelDto,
  LineFilterDto,
  LineRowDto,
  SuggestionLevelDto,
  LineStatusDto,
  ImportBankFileDto,
  MatchChoiceDto,
} from '@/api/generated/types'
import { useAllAccounts, useAllCommodities } from '@/api/queries'
import { useCommandRegistry } from '@/commands/registry'
import OAmount from '@/design-system/components/OAmount.vue'
import OButton from '@/design-system/components/OButton.vue'
import OContextMenu from '@/design-system/components/OContextMenu.vue'
import OIconButton from '@/design-system/components/OIconButton.vue'
import OCombobox from '@/design-system/components/OCombobox.vue'
import NoteLine from '@/features/register/NoteLine.vue'
import OIcon from '@/design-system/components/OIcon.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OEmptyState from '@/design-system/components/OEmptyState.vue'
import OSkeleton from '@/design-system/components/OSkeleton.vue'
import OTable from '@/design-system/components/OTable.vue'
import type { MenuItem } from '@/design-system/components/menu'
import type { OColumn } from '@/design-system/components/table'
import { useAccountDialogs } from '@/features/accounts/dialogs'
import {
  categoryActions,
  categoryOptions,
  createCategoryClass,
  type CreateCategory,
} from '@/features/register/entry-options'
import { useFormat } from '@/i18n/context'
import { commodityView } from '@/i18n/format/commodity'
import { formatDate } from '@/i18n/format/date'
import { formatDecimal } from '@/i18n/format/number'
import { useToast } from '@/design-system/components/toast'
import { useConnectionStore } from '@/stores/connection'
import { usePrefsStore } from '@/stores/prefs'
import MatchBadge from './MatchBadge.vue'
import SuggestionBadge from './SuggestionBadge.vue'
import LineDetailsDialog from './LineDetailsDialog.vue'
import { NONE, reasonText, statementError, STATUS_KEY } from './present'
import { reviewCommands, type ReviewOps } from './review-commands'
import { reviewKeys, useReviewLines, useReviewSummary } from './review'
import ReviewFilterBar from './ReviewFilterBar.vue'
import ReviewSummaryBar from './ReviewSummaryBar.vue'
import SetCategoryDialog from './SetCategoryDialog.vue'
import type { ReviewSummaryDto } from '@/api/generated/types'

/**
 * The review (FEAT-IMPORT-BANK 5): filters, the virtualised table of lines with their
 * statuses, categories and matches, and the summary bar. The decisions live in the core;
 * this only asks for pages and sends changes.
 */
const props = defineProps<{ source: string; target: AccountDto; seed: ReviewSummaryDto }>()
const emit = defineEmits<{
  /** How many lines carry a decision not imported yet (2.5); leaving asks while any do. */
  decisions: [count: number]
  /** The lines were imported; `left` of them remain. */
  imported: [done: Extract<ImportBankFileDto, { kind: 'done' }>]
}>()
const i18n = useI18n()
const { t } = i18n
const client = useClient()
const queryClient = useQueryClient()
const prefs = usePrefsStore()
const format = useFormat()
const accounts = useAllAccounts()
const commodities = useAllCommodities()
const registry = useCommandRegistry()
const toast = useToast()
const connection = useConnectionStore()

const source = toRef(props, 'source')
const filter = ref<LineFilterDto>('all')
const text = ref('')
const lines = useReviewLines(source, filter, text)
const { summary, changed } = useReviewSummary(source, props.seed)
watch(
  () => summary.value.decisions,
  (n) => {
    emit('decisions', n)
  },
  { immediate: true },
)
const expert = computed(() => prefs.prefs.expert)

const commodity = computed(() => {
  const c = (commodities.data.value ?? []).find((x) => x.id === props.target.commodity)
  return c ? commodityView(c) : { kind: 'currency' as const, code: '', scale: 2 }
})
const byId = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))

// --- Selection and what the commands apply to ---
const selectedKeys = ref<ReadonlySet<string>>(new Set())
const keyOf = (r: LineRowDto) => String(r.id)
const selectedRows = computed(() =>
  lines.rows.value.filter((r): r is LineRowDto => r !== null && selectedKeys.value.has(keyOf(r))),
)
const idsWhere = (status: LineStatusDto[]) =>
  selectedRows.value.filter((r) => status.includes(r.status)).map((r) => r.id)

const error = ref<string | null>(null)
function fail(e: unknown): void {
  error.value = statementError(
    e,
    (k, p) => t(k, p ?? {}),
    (k) => i18n.te(k),
  )
}
async function send(run: () => Promise<ReviewSummaryDto>): Promise<void> {
  error.value = null
  try {
    await changed(await run())
  } catch (e) {
    fail(e)
  }
}

/** Import ready lines (section 7): saved, or the account changed and the lines are matched again. */
const committing = ref(false)
const canCommit = () => summary.value.ready > 0 && !committing.value && !connection.readOnly
async function commit(): Promise<void> {
  if (!canCommit()) return
  committing.value = true
  error.value = null
  try {
    const dto = await client.call('import_bank_file', { source: props.source })
    if (dto.kind === 'changed') {
      toast.show({ text: t('import_bank.changed', { account: props.target.name }) })
      await changed(dto.summary)
      return
    }
    // The statement's own queries start over for what is left; everything else changed too.
    queryClient.removeQueries({ queryKey: reviewKeys.lines(props.source) })
    queryClient.removeQueries({ queryKey: reviewKeys.summary(props.source) })
    await queryClient.invalidateQueries({
      predicate: (q) => !String(q.queryKey[0]).startsWith('statement_'),
    })
    emit('imported', dto)
  } catch (e) {
    fail(e)
  } finally {
    committing.value = false
  }
}
const setCategory = (ids: number[], category: string | null) =>
  send(() => client.call('statement_set_category', { source: props.source, lines: ids, category }))
const acceptSuggestions = (ids: number[]) =>
  send(() => client.call('statement_accept_suggestions', { source: props.source, lines: ids }))
const choose = (line: number, choice: MatchChoiceDto, split: string | null) =>
  send(() => client.call('statement_set_choice', { source: props.source, line, choice, split }))
const categoryName = (c: CategoryLabelDto): string =>
  c.kind === 'account' ? (byId.value.get(c.account)?.name ?? '') : t('import_bank.match.split')
const setSkipped = (ids: number[], skipped: boolean) =>
  send(() => client.call('statement_set_skipped', { source: props.source, lines: ids, skipped }))

// --- Category choices (FEAT-IMPORT-BANK 5.3) ---
/** Accounts in the target's currency, in the register's order and with its creation actions. */
const options = computed(() =>
  categoryOptions(
    (accounts.data.value ?? []).filter(
      (a) => a.commodity === props.target.commodity || a.placeholder,
    ),
    {
      self: new Set([props.target.id]),
      expert: expert.value,
      language: prefs.language,
      t: (k, p) => t(k, p ?? {}),
    },
  ),
)
const createActions = (q: string) => categoryActions(q, options.value, (k, p) => t(k, p ?? {}))

/** "Create category '…'": inline, or through the account dialog (FEAT-REGISTER 5.7). */
async function createCategory(action: CreateCategory, name: string, amount: string) {
  if (action === 'dialog')
    return await useAccountDialogs().openAddForEntry({ category: true, name })
  const direction = amount.startsWith('-') ? 'minus' : 'plus'
  const done = await client.call('create_account', {
    draft: {
      name,
      class: createCategoryClass(props.target, direction),
      kind: 'category',
      commodity: { kind: 'existing', id: props.target.commodity },
      parent: null,
      placeholder: false,
      hidden: false,
      code: null,
      description: null,
      notes: null,
      statement_ref: null,
    },
    starting_balance: null,
  })
  await queryClient.invalidateQueries({ queryKey: ['accounts'] })
  return done.value.id
}
async function onCreate(action: string, name: string, ids: number[], amount: string) {
  try {
    const id = await createCategory(action as CreateCategory, name, amount)
    if (id !== null) await setCategory(ids, id)
  } catch (e) {
    fail(e)
  }
}

// --- Rows ---
const dateText = (d: string) => formatDate(d, format.value, 'medium')
const reason = (r: LineRowDto) =>
  reasonText(r.reason, r.reason_params, (k, p) => t(k, p ?? {}), dateText)
const STATUS_ICONS = {
  new: CirclePlus,
  match: Link2,
  already_imported: CircleCheck,
  skipped: SkipForward,
  problem: TriangleAlert,
} as const

/** Run a line's suggestion command, then put the focus on its Category field (AC18). */
async function answerSuggestion(e: MouseEvent, run: () => Promise<void>): Promise<void> {
  const cell =
    e.currentTarget instanceof Element ? e.currentTarget.closest('.review__category') : null
  await run()
  await nextTick()
  cell?.querySelector<HTMLElement>('input')?.focus()
}
/** The marker with its buttons to accept or clear the suggestion (FEAT-IMPORT-RULES-AC18). */
function suggestionControls(r: LineRowDto, level: SuggestionLevelDto, category: string): VNode {
  return h('span', { class: 'review__suggestion' }, [
    h(SuggestionBadge, { level, category: byId.value.get(category)?.name ?? '' }),
    h(OIconButton, {
      icon: Check,
      label: t('import_bank.suggestion.accept_for', { description: r.description }),
      onClick: (e: MouseEvent) => void answerSuggestion(e, () => acceptSuggestions([r.id])),
    }),
    h(OIconButton, {
      icon: X,
      label: t('import_bank.suggestion.clear_for', { description: r.description }),
      onClick: (e: MouseEvent) => void answerSuggestion(e, () => setCategory([r.id], null)),
    }),
  ])
}

const columns = computed<OColumn<LineRowDto>[]>(() => {
  const cols: OColumn<LineRowDto>[] = [
    {
      id: 'status',
      header: t('import_bank.column.status'),
      width: 'calc(var(--o-space-9) * 2.5)',
      cell: (r): VNode =>
        h('span', { class: 'review__status' }, [
          h(OIcon, { icon: STATUS_ICONS[r.status] }),
          t(STATUS_KEY[r.status]),
        ]),
    },
    {
      id: 'date',
      header: t('import_bank.column.date'),
      width: 'calc(var(--o-space-9) * 2)',
      cell: (r) => (r.date === null ? NONE : dateText(r.date)),
    },
    {
      id: 'description',
      header: t('import_bank.column.description'),
      minWidth: 'calc(var(--o-space-9) * 4)',
      cell: (r): VNode => {
        const why = reason(r)
        return h('span', { class: 'review__description' }, [
          h('span', [
            r.description,
            why === null ? null : h('span', { class: 'review__reason' }, ` · ${why}`),
          ]),
          h(NoteLine, { text: r.payment_text }),
        ])
      },
    },
  ]
  if (expert.value) {
    cols.push({
      id: 'number',
      header: t('register.column.number'),
      width: 'calc(var(--o-space-9) * 1.5)',
      cell: (r) => r.number ?? '',
    })
  }
  cols.push(
    {
      id: 'category',
      header: t(expert.value ? 'register.column.transfer.expert' : 'import_bank.column.category'),
      minWidth: 'calc(var(--o-space-9) * 4)',
      cell: (r): VNode | string => {
        if (r.status === 'new' && r.amount !== null) {
          const amount = r.amount
          const combobox = h(OCombobox<string>, {
            modelValue: r.category,
            label: t('import_bank.review.category_for', { description: r.description }),
            options: options.value,
            create: createActions,
            'onUpdate:modelValue': (v: string | null) => void setCategory([r.id], v),
            onCreate: (id: string, q: string) => void onCreate(id, q, [r.id], amount),
          })
          // Always wrapped: when the suggestion's badge goes, the field must not be
          // remounted, or it would lose the focus Enter left on it.
          return h('span', { class: 'review__category' }, [
            combobox,
            r.suggested === null || r.category === null
              ? null
              : suggestionControls(r, r.suggested, r.category),
          ])
        }
        return r.category === null ? '' : (byId.value.get(r.category)?.name ?? '')
      },
    },
    {
      id: 'amount',
      header: t('import_bank.column.amount'),
      width: 'calc(var(--o-space-9) * 2)',
      numeric: true,
      cell: (r): VNode | string =>
        r.amount === null
          ? NONE
          : h(OAmount, { value: r.amount, commodity: commodity.value, role: 'flow' }),
    },
    {
      id: 'match',
      header: t('import_bank.column.match'),
      width: 'calc(var(--o-space-9) * 2)',
      cell: (r): VNode | string =>
        r.status !== 'match' || r.score === null
          ? ''
          : h(MatchBadge, {
              key: `${String(r.id)}:${r.choice ?? ''}`,
              source: props.source,
              row: r,
              commodity: commodity.value,
              categoryName,
              onChoose: (c: MatchChoiceDto, s: string | null) => void choose(r.id, c, s),
            }),
    },
  )
  return cols
})

// --- Commands ---
const categoryDialog = ref(false)
const details = ref<LineRowDto | null>(null)
/** The one selected line that is a match, for the choice keys. */
const matchRow = (): LineRowDto | null => {
  const [only, ...rest] = selectedRows.value
  return only?.status === 'match' && rest.length === 0 ? only : null
}
/** The selected New lines whose category is still a suggestion (FEAT-IMPORT-RULES 4.7). */
const suggestedIds = () =>
  selectedRows.value.filter((r) => r.status === 'new' && r.suggested !== null).map((r) => r.id)
const ops: ReviewOps = {
  canSetCategory: () => idsWhere(['new']).length > 0,
  setCategory: () => {
    categoryDialog.value = true
  },
  canAcceptSuggestion: () => suggestedIds().length > 0,
  acceptSuggestion: () => acceptSuggestions(suggestedIds()),
  canSkip: () => idsWhere(['new', 'match']).length > 0,
  skip: () => setSkipped(idsWhere(['new', 'match']), true),
  canInclude: () => idsWhere(['skipped']).length > 0,
  include: () => setSkipped(idsWhere(['skipped']), false),
  canChoose: (choice) => {
    const r = matchRow()
    return r !== null && !(choice === 'use_bank' && r.reconciled_match)
  },
  choose: (choice) => {
    const r = matchRow()
    return r === null ? undefined : choose(r.id, choice, null)
  },
  canCommit,
  commit,
}
onBeforeUnmount(registry.register(reviewCommands(ops)))

const rowMenuItems = computed<MenuItem[]>(() =>
  (
    [
      [
        'import.setCategory',
        'command.import.set_category',
        'K',
        ops.canSetCategory,
        ops.setCategory,
      ],
      [
        'import.acceptSuggestion',
        'command.import.accept_suggestion',
        'A',
        ops.canAcceptSuggestion,
        ops.acceptSuggestion,
      ],
      ['import.skip', 'command.import.skip', 'Delete', ops.canSkip, ops.skip],
      ['import.include', 'command.import.include', 'Shift+Delete', ops.canInclude, ops.include],
    ] as const
  )
    .filter(([, , , can]) => can())
    .map(([id, label, shortcut, , run]) => ({
      id,
      label: t(label),
      shortcut,
      run: () => {
        void run()
      },
    })),
)

async function applyCategory(category: string) {
  categoryDialog.value = false
  await setCategory(idsWhere(['new']), category)
}
async function createForSelection(action: string, name: string) {
  const first = selectedRows.value[0]
  await onCreate(action, name, idsWhere(['new']), first?.amount ?? '0')
  categoryDialog.value = false
}

const n = (value: number) => formatDecimal(String(value), format.value.formats, 0)
const selectedCount = computed(() => selectedRows.value.length)
const filtering = computed(() => filter.value !== 'all' || text.value !== '')
</script>

<template>
  <div class="review">
    <ReviewSummaryBar
      :summary="summary"
      :account-name="target.name"
      :commodity="commodity"
      :busy="committing || connection.readOnly"
      @commit="commit()"
    />
    <ReviewFilterBar v-model:filter="filter" v-model:text="text" :counts="lines.counts.value" />
    <div class="review__selection" role="toolbar" :aria-label="t('import_bank.review.toolbar')">
      <span class="review__selected" aria-live="polite">{{
        t('import_bank.review.selected', { n: n(selectedCount) })
      }}</span>
      <OButton :disabled="!ops.canSetCategory()" @click="ops.setCategory()">{{
        t('command.import.set_category')
      }}</OButton>
      <OButton :disabled="!ops.canSkip()" @click="ops.skip()">{{
        t('command.import.skip')
      }}</OButton>
      <OButton :disabled="!ops.canInclude()" @click="ops.include()">{{
        t('command.import.include')
      }}</OButton>
    </div>
    <OInlineMessage v-if="error" tone="danger">{{ error }}</OInlineMessage>
    <OInlineMessage v-if="lines.isError.value" tone="danger">
      {{ t('import_bank.review.error') }}
      <template #action>
        <OButton @click="lines.refetch()">{{ t('shell.fatal.retry') }}</OButton>
      </template>
    </OInlineMessage>
    <OSkeleton v-if="lines.isPending.value" :rows="6" />
    <OEmptyState
      v-else-if="lines.total.value === 0 && !lines.isError.value"
      :title="t(filtering ? 'import_bank.review.no_results' : 'import_bank.empty.no_lines')"
      text=""
    >
      <template #actions>
        <OButton
          @click="
            () => {
              filter = 'all'
              text = ''
            }
          "
          >{{ t('import_bank.review.show_all') }}</OButton
        >
      </template>
    </OEmptyState>
    <div v-else class="review__table">
      <OContextMenu :items="rowMenuItems" :disabled="rowMenuItems.length === 0">
        <OTable
          :rows="lines.rows.value"
          :columns="columns"
          :row-key="keyOf"
          :label="t('import_bank.review.table')"
          selection="multiple"
          :selected-keys="selectedKeys"
          :muted="(r: LineRowDto) => r.status === 'already_imported' || r.status === 'skipped'"
          @update:selected-keys="(k: ReadonlySet<string>) => (selectedKeys = k)"
          @activate="(r: LineRowDto) => (details = r)"
          @range="lines.setRange"
        />
      </OContextMenu>
    </div>
    <SetCategoryDialog
      v-if="categoryDialog"
      :options="options"
      :count="idsWhere(['new']).length"
      :create="createActions"
      @apply="applyCategory"
      @create="createForSelection"
      @close="categoryDialog = false"
    />
    <LineDetailsDialog
      v-if="details"
      :line="details"
      :commodity="commodity"
      :expert="expert"
      :reason="reason(details)"
      @close="details = null"
    />
  </div>
</template>

<style scoped>
.review {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-4);
  min-block-size: 0;
  flex: 1;
}
.review__selection {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--o-space-3);
}
.review__selected {
  color: var(--o-color-text-muted);
  margin-inline-end: var(--o-space-3);
}
.review__table {
  flex: 1;
  min-block-size: calc(var(--o-space-9) * 4);
}
.review :deep(.review__status) {
  display: inline-flex;
  align-items: center;
  gap: var(--o-space-2);
}
.review :deep(.review__category) {
  display: inline-flex;
  align-items: center;
  gap: var(--o-space-3);
}
.review :deep(.review__suggestion) {
  display: inline-flex;
  align-items: center;
  gap: var(--o-space-1);
}
.review :deep(.review__description) {
  display: flex;
  flex-direction: column;
  min-inline-size: 0;
}
.review :deep(.review__reason) {
  color: var(--o-color-text-muted);
}
</style>
