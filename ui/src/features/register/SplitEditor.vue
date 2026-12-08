<script setup lang="ts">
import { TriangleAlert, X } from '@lucide/vue'
import { computed, nextTick, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AccountDto, CommodityDto } from '@/api/generated/types'
import OButton from '@/design-system/components/OButton.vue'
import OCombobox from '@/design-system/components/OCombobox.vue'
import OField from '@/design-system/components/OField.vue'
import OIcon from '@/design-system/components/OIcon.vue'
import OIconButton from '@/design-system/components/OIconButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OTextInput from '@/design-system/components/OTextInput.vue'
import { useFormat } from '@/i18n/context'
import { commodityView, type CommodityView } from '@/i18n/format/commodity'
import { formatMoney } from '@/i18n/format/money'
import type { UiLanguage } from '@/i18n/locale'
import ConvertedField from './ConvertedField.vue'
import EntryAmountField from './EntryAmountField.vue'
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
  <div ref="root" class="split-editor">
    <div
      v-for="(l, i) in form.lines"
      :key="l.key"
      class="split-editor__line"
      role="group"
      :aria-label="t('register.split.line', { n: String(i + 1) })"
      :data-line="l.key"
    >
      <OField
        :label="t(expert ? 'register.column.transfer.expert' : 'register.column.category')"
        data-part="category"
        v-bind="errorOf(`line:${l.key}:category`)"
      >
        <OCombobox
          :model-value="l.account"
          :label="t(expert ? 'register.column.transfer.expert' : 'register.column.category')"
          :options="categories"
          :create="(q: string) => categoryActions(q, categories, (k, p) => t(k, p ?? {}))"
          @update:model-value="(a) => updateLine(l.key, { account: a, convertedTouched: false })"
          @create="(id, q) => emit('createCategory', id as CreateCategory, q, l.key)"
        />
      </OField>
      <OField :label="t('register.entry.field.memo')">
        <OTextInput
          :model-value="l.memo"
          @update:model-value="(m) => updateLine(l.key, { memo: m })"
        />
      </OField>
      <EntryAmountField
        data-part="amount"
        :model-value="l.portion"
        :commodity="money"
        :register="register"
        :expert="expert"
        :label="t('register.entry.field.amount')"
        :error="err(`line:${l.key}:amount`)"
        @update:model-value="(p) => updateLine(l.key, { portion: p })"
        @keydown="(e: KeyboardEvent) => onAmountKeydown(e, i)"
      />
      <ConvertedField
        v-if="converted(l) && currency"
        :key="(converted(l) as CommodityDto).id"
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
      <OIconButton
        v-if="!isLast(i)"
        :label="t('register.split.remove')"
        :icon="X"
        @click="remove(l.key)"
      />
    </div>
    <p
      class="split-editor__footer"
      :class="{ 'split-editor__footer--warning': rest.kind !== 'none' }"
      role="status"
    >
      <template v-if="rest.kind === 'none'">
        {{ t('register.split.left_label') }}: {{ formatMoney('0', money, ctx) }}
      </template>
      <template v-else>
        <span data-icon="triangle-alert"><OIcon :icon="TriangleAlert" /></span>
        {{ restText }}
      </template>
    </p>
    <OInlineMessage v-if="unassigned && rest.kind !== 'none'" tone="danger">
      {{ errorText }}
      <template #action>
        <OButton @click="onPutRest">{{ t('register.split.put_rest') }}</OButton>
      </template>
    </OInlineMessage>
  </div>
</template>

<style scoped>
.split-editor {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-3);
  inline-size: 100%;
}
.split-editor__line {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: var(--o-space-3);
}
.split-editor__footer {
  display: flex;
  align-items: center;
  gap: var(--o-space-2);
  margin: 0;
  font-size: var(--o-text-sm);
  color: var(--o-color-text-muted);
}
.split-editor__footer--warning {
  color: var(--o-color-warning);
}
</style>
