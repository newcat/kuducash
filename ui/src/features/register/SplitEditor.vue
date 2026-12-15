<script setup lang="ts">
import { TriangleAlert, X } from '@lucide/vue'
import { computed, nextTick, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AccountDto, CommodityDto } from '@/api/generated/types'
import KButton from '@/design-system/components/KButton.vue'
import KCombobox from '@/design-system/components/KCombobox.vue'
import KField from '@/design-system/components/KField.vue'
import KIcon from '@/design-system/components/KIcon.vue'
import KIconButton from '@/design-system/components/KIconButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KTextInput from '@/design-system/components/KTextInput.vue'
import { useFormat } from '@/i18n/context'
import { commodityView, type CommodityView } from '@/i18n/format/commodity'
import { formatMoney } from '@/i18n/format/money'
import type { UiLanguage } from '@/i18n/locale'
import ConvertedField from './ConvertedField.vue'
import EntryAmountField from './EntryAmountField.vue'
import { place, type EntryGrid, type EntryLayout } from './entry-layout'
import {
  filledLines,
  leftToAssign,
  putRest,
  removeLine,
  touch,
  withSpare,
  type EntryFormState,
  type FieldError,
  type LineState,
} from './entry-form'
import { categoryActions, categoryOptions, type CreateCategory } from './entry-options'

/**
 * The plain split editor (FEAT-REGISTER 7.2, 7.4–7.6): the lines of the other side below
 * the row's total, with "Left to assign" as a preview the core's answer replaces.
 */
const props = defineProps<{
  form: EntryFormState
  register: AccountDto
  accounts: readonly AccountDto[]
  expert: boolean
  language: UiLanguage
  errors: Readonly<Record<string, FieldError>>
  commodityOf: (account: string) => CommodityDto | undefined
  currency: CommodityDto | undefined
  needsConverted: (account: string) => boolean
  /** The core refused to save because the lines don't add up (entry.unassigned). */
  unassigned: boolean
  /** Lines in the register's columns, or wrapping with labels (§5.10, §7.1). */
  layout: EntryLayout
  grid: EntryGrid
}>()
const emit = defineEmits<{
  edit: [apply: (form: EntryFormState) => EntryFormState]
  /** A Create category action was chosen in a line's category field (§5.7). */
  createCategory: [action: CreateCategory, name: string, line: string]
}>()
const { t } = useI18n()
const ctx = useFormat()

/** As in EntryFields: edits are functions of the form the parent holds at that moment. */
function edit(apply: (f: EntryFormState) => EntryFormState) {
  emit('edit', apply)
}
function updateLine(key: string, patch: Partial<LineState>) {
  edit((f) =>
    withSpare(
      touch({ ...f, lines: f.lines.map((l) => (l.key === key ? { ...l, ...patch } : l)) }, 'split'),
    ),
  )
}

const filled = computed(() => filledLines(props.form).length)
const isLast = (i: number) => i === props.form.lines.length - 1
const categories = computed(() =>
  categoryOptions(props.accounts, {
    self: new Set([
      props.register.id,
      ...(props.form.account === null ? [] : [props.form.account]),
    ]),
    expert: props.expert,
    language: props.language,
    t: (k, p) => t(k, p ?? {}),
  }),
)
const UNKNOWN: CommodityView = { kind: 'currency', code: 'XXX', scale: 2 }
const money = computed<CommodityView>(() =>
  props.currency === undefined ? UNKNOWN : commodityView(props.currency),
)
const converted = (l: LineState) =>
  l.account !== null && props.needsConverted(l.account) ? props.commodityOf(l.account) : undefined
const err = (key: string) => {
  const e = props.errors[key]
  return e === undefined ? undefined : t(e.key, e.params ?? {})
}
const errorOf = (key: string): { error?: string } => {
  const e = err(key)
  return e === undefined ? {} : { error: e }
}

const columns = computed(() => props.layout === 'columns')
const at = (column: string | null, row: number) => place(props.layout, column, row)
/** This account's line (§7.2): the account the total is for, and its split's memo. */
const ownName = computed(() => {
  const id = props.form.account ?? props.register.id
  return props.accounts.find((a) => a.id === id)?.name ?? props.register.name
})
function updateOwnMemo(memo: string) {
  edit((f) => touch({ ...f, memo }, 'split'))
}
/** The footer, right-aligned with the lines' amounts (§7.2). */
const footerPlace = computed(() => at(`${props.grid.description} / ${props.grid.trail ?? '-1'}`, 1))

const rest = computed(() => leftToAssign(props.form))
const restText = computed(() => {
  const amount = formatMoney(rest.value.amount, money.value, ctx.value)
  return rest.value.kind === 'too_much'
    ? t('register.split.too_much', { amount })
    : t('register.split.left', { amount })
})
const errorText = computed(() => {
  const amount = formatMoney(rest.value.amount, money.value, ctx.value)
  return rest.value.kind === 'too_much'
    ? t('register.split.too_much_error', { amount })
    : t('register.split.assign_rest', { amount })
})

const root = ref<HTMLElement | null>(null)
async function focusLine(key: string, part: 'category' | 'amount') {
  await nextTick()
  const el = root.value?.querySelector<HTMLInputElement>(
    `[data-line="${key}"] [data-part="${part}"] input`,
  )
  el?.focus()
}

/** Enter in the last line's amount moves on to a new line instead of saving (§7.2). */
function onAmountKeydown(e: KeyboardEvent, i: number) {
  // The line's buttons sit inside the amount field too; their Enter is their own.
  if (!(e.target instanceof HTMLInputElement)) return
  if (e.key !== 'Enter' || i !== filled.value - 1) return
  e.preventDefault()
  let key = ''
  edit((f) => {
    const spare = withSpare(f)
    key = (spare.lines[spare.lines.length - 1] as LineState).key
    return spare
  })
  void focusLine(key, 'category')
}

function remove(key: string) {
  edit((f) => removeLine(f, key))
}

function onPutRest() {
  let key = ''
  edit((f) => {
    const r = putRest(f)
    key = r.key
    return r.form
  })
  void focusLine(key, 'category')
}

defineExpose({
  focusLine,
  /** The line holding focus, for the palette's Remove line. */
  focusedLine: (): string | null =>
    (document.activeElement?.closest('[data-line]') as HTMLElement | null)?.dataset.line ?? null,
  remove,
})
</script>

<template>
  <div ref="root" class="split-editor" :class="`split-editor--${layout}`">
    <div class="split-editor__line" role="group" :aria-label="ownName" data-line="own">
      <KField
        :label="t('register.entry.field.memo')"
        :hide-label="columns"
        class="split-editor__cell"
        data-part="own-memo"
        :style="at(grid.description, 1)"
      >
        <KTextInput
          :model-value="form.memo"
          v-bind="columns ? { placeholder: t('register.entry.field.memo') } : {}"
          @update:model-value="updateOwnMemo"
        />
      </KField>
      <span class="split-editor__cell split-editor__own" :style="at(grid.category, 1)">{{
        ownName
      }}</span>
    </div>
    <div
      v-for="(l, i) in form.lines"
      :key="l.key"
      class="split-editor__line"
      role="group"
      :aria-label="t('register.split.line', { n: String(i + 1) })"
      :data-line="l.key"
    >
      <KField
        :label="t('register.entry.field.memo')"
        :hide-label="columns"
        class="split-editor__cell"
        data-part="memo"
        :style="at(grid.description, 1)"
      >
        <KTextInput
          :model-value="l.memo"
          v-bind="columns ? { placeholder: t('register.entry.field.memo') } : {}"
          @update:model-value="(m) => updateLine(l.key, { memo: m })"
        />
      </KField>
      <KField
        :label="t(expert ? 'register.column.transfer.expert' : 'register.column.category')"
        :hide-label="columns"
        class="split-editor__cell"
        data-part="category"
        :style="at(grid.category, 1)"
        v-bind="errorOf(`line:${l.key}:category`)"
      >
        <KCombobox
          :model-value="l.account"
          :label="t(expert ? 'register.column.transfer.expert' : 'register.column.category')"
          :options="categories"
          :create="(q: string) => categoryActions(q, categories, (k, p) => t(k, p ?? {}))"
          @update:model-value="(a) => updateLine(l.key, { account: a, convertedTouched: false })"
          @create="(id, q) => emit('createCategory', id as CreateCategory, q, l.key)"
        />
      </KField>
      <EntryAmountField
        data-part="amount"
        class="split-editor__amount"
        :model-value="l.portion"
        :commodity="money"
        :register="register"
        :expert="expert"
        :label="t('register.entry.field.amount')"
        :error="err(`line:${l.key}:amount`)"
        :layout="layout"
        :amount-column="grid.lineAmount"
        :direction-column="grid.trail ?? grid.lineAmount"
        :direction-row="grid.trail === null ? 2 : 1"
        toggle
        @update:model-value="(p) => updateLine(l.key, { portion: p })"
        @keydown="(e: KeyboardEvent) => onAmountKeydown(e, i)"
      >
        <template #trail>
          <KIconButton
            v-if="!isLast(i)"
            :label="t('register.split.remove')"
            :icon="X"
            @click="remove(l.key)"
          />
        </template>
      </EntryAmountField>
      <ConvertedField
        v-if="converted(l) && currency"
        :key="(converted(l) as CommodityDto).id"
        class="split-editor__cell"
        :style="at(grid.belowAmount, grid.trail === null ? 3 : 2)"
        :commodity="converted(l) as CommodityDto"
        :other="currency"
        :date="form.date"
        :source="l.portion.magnitude"
        :model-value="l.converted"
        :touched="l.convertedTouched"
        :error="err(`converted:${l.key}`)"
        @update:model-value="(v) => updateLine(l.key, { converted: v })"
        @update:touched="(v) => updateLine(l.key, { convertedTouched: v })"
      />
    </div>
    <div class="split-editor__line">
      <p
        class="split-editor__cell split-editor__footer"
        :class="{ 'split-editor__footer--warning': rest.kind !== 'none' }"
        :style="footerPlace"
        role="status"
      >
        <template v-if="rest.kind === 'none'">
          {{ t('register.split.left_label') }}: {{ formatMoney('0', money, ctx) }}
        </template>
        <template v-else>
          <span data-icon="triangle-alert"><KIcon :icon="TriangleAlert" /></span>
          {{ restText }}
        </template>
      </p>
    </div>
    <KInlineMessage v-if="unassigned && rest.kind !== 'none'" tone="danger">
      {{ errorText }}
      <template #action>
        <KButton @click="onPutRest">{{ t('register.split.put_rest') }}</KButton>
      </template>
    </KInlineMessage>
  </div>
</template>

<style scoped>
.split-editor {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-2);
  inline-size: 100%;
}
.split-editor--stacked {
  gap: var(--k-space-3);
}
.split-editor--stacked .split-editor__line {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: var(--k-space-3);
}
/* Each line is a row of the register's columns (FEAT-REGISTER 7.1). */
.split-editor--columns .split-editor__line {
  display: grid;
  grid-template-columns: var(--k-table-columns);
  align-items: start;
  row-gap: var(--k-space-2);
}
.split-editor--columns .split-editor__cell {
  min-inline-size: 0;
  padding-inline: var(--k-cell-padding-x);
}
.split-editor__footer {
  display: flex;
  align-items: center;
  gap: var(--k-space-2);
  margin: 0;
  font-size: var(--k-text-sm);
  color: var(--k-color-text-muted);
}
.split-editor--columns .split-editor__footer {
  justify-content: flex-end;
}
.split-editor__footer--warning {
  color: var(--k-color-warning);
}
</style>
