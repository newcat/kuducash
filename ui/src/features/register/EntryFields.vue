<script setup lang="ts">
import { useQuery } from '@tanstack/vue-query'
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import type { AccountDto, CommodityDto } from '@/api/generated/types'
import { queryKeys } from '@/api/queries'
import OButton from '@/design-system/components/OButton.vue'
import OCombobox from '@/design-system/components/OCombobox.vue'
import ODateInput from '@/design-system/components/ODateInput.vue'
import OField from '@/design-system/components/OField.vue'
import OTextInput from '@/design-system/components/OTextInput.vue'
import { commodityView, type CommodityView } from '@/i18n/format/commodity'
import type { UiLanguage } from '@/i18n/locale'
import { debounce } from '@/lib/debounce'
import ConvertedField from './ConvertedField.vue'
import EntryAmountField from './EntryAmountField.vue'
import {
  touch,
  type EntryFormState,
  type FieldError,
  type LineState,
  type Touched,
} from './entry-form'
import {
  categoryActions,
  categoryOptions,
  scopeAccountOptions,
  type CreateCategory,
} from './entry-options'

/** The fields of an entry, in the Tab order of FEAT-REGISTER 5.2. */
const props = defineProps<{
  form: EntryFormState
  register: AccountDto
  accounts: readonly AccountDto[]
  scope: ReadonlySet<string>
  showNumber: boolean
  expert: boolean
  language: UiLanguage
  errors: Readonly<Record<string, FieldError>>
  warning: string | null
  commodityOf: (account: string) => CommodityDto | undefined
  /** The form's transaction currency. */
  currency: CommodityDto | undefined
  /** The account's commodity differs from the transaction currency (shares, or USD). */
  ownConverted: boolean
  needsConverted: (account: string) => boolean
  /** Description suggestions and QuickFill are on (Prefs.quickFill, FEAT-REGISTER 6.4). */
  quickFill: boolean
  /** Which split editor is open below these fields, if any (§7). */
  splitting: 'plain' | 'expert' | null
  /** Why the fields are disabled, shown under the first one (§12.3). */
  pausedHint?: string | null
}>()
const emit = defineEmits<{
  /** An edit, applied by the parent to the form it holds now. */
  edit: [apply: (form: EntryFormState) => EntryFormState]
  /** A suggested description was chosen: QuickFill from it (§6.2). */
  pick: [description: string]
  /** The Split button: open the split editor (§5.2.6). */
  split: []
  /** A Create category action was chosen in the category field (§5.7). */
  createCategory: [action: CreateCategory, name: string]
}>()
const { t } = useI18n()

const byId = computed(() => new Map(props.accounts.map((a) => [a.id, a])))
const err = (key: string) => {
  const e = props.errors[key]
  return e === undefined ? undefined : t(e.key, e.params ?? {})
}
/** OField's error prop, present only when there is one (exactOptionalPropertyTypes). */
const errorOf = (key: string): { error?: string } => {
  const e = err(key)
  return e === undefined ? {} : { error: e }
}

/**
 * Edits go up as functions of the form, applied to the form the parent holds at that moment:
 * props lag until the parent re-renders, and an edit built from them could undo a change
 * made meanwhile (two emits of one keystroke, or Split opened while a field still emits).
 */
function update(patch: Partial<EntryFormState>, touched?: Touched) {
  emit('edit', (f) => {
    const merged = { ...f, ...patch }
    return touched === undefined ? merged : touch(merged, touched)
  })
}
const line = computed<LineState | undefined>(() => props.form.lines[0])
function updateLine(patch: Partial<LineState>, touched?: Touched) {
  emit('edit', (f) => {
    const first = f.lines[0]
    if (first === undefined) return f
    const next = { ...f, lines: [{ ...first, ...patch }, ...f.lines.slice(1)] }
    return touched === undefined ? next : touch(next, touched)
  })
}

const accountOptions = computed(() => scopeAccountOptions(props.accounts, props.scope, byId.value))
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
const own = computed<CommodityView>(() => {
  const c = props.commodityOf(props.form.account ?? props.register.id)
  return c === undefined ? UNKNOWN : commodityView(c)
})
const lineCommodity = computed(() => {
  const a = line.value?.account ?? null
  return a !== null && props.needsConverted(a) ? props.commodityOf(a) : undefined
})
const ownCommodity = computed(() => props.commodityOf(props.form.account ?? props.register.id))

// --- Description suggestions (FEAT-REGISTER 6.1; NFR-PERFORMANCE 3.4: debounced) ---
const client = useClient()
const SUGGEST_DEBOUNCE_MS = 100
const SUGGESTIONS = 8
const asked = ref('')
const ask = debounce((d: string) => {
  asked.value = d.trim()
}, SUGGEST_DEBOUNCE_MS)
watch(
  () => props.form.description,
  (d) => {
    if (props.quickFill) ask(d)
  },
)
onBeforeUnmount(() => {
  ask.cancel()
})
const suggestAccount = computed(() => props.form.account ?? props.register.id)
const suggestions = useQuery({
  queryKey: computed(() => queryKeys.descriptionSuggestions(suggestAccount.value, asked.value)),
  queryFn: () =>
    client.call('description_suggestions', {
      account: suggestAccount.value,
      query: asked.value,
      limit: SUGGESTIONS,
    }),
  enabled: computed(() => props.quickFill && asked.value !== ''),
})
const descriptionOptions = computed(() =>
  props.form.description.trim() === ''
    ? []
    : (suggestions.data.value ?? []).map((d) => ({ value: d, label: d })),
)

const noteOpen = ref(false)
const showNote = computed(() => props.expert || props.form.memo !== '' || noteOpen.value)
const root = ref<HTMLElement | null>(null)
async function openNote() {
  noteOpen.value = true
  await nextTick()
  root.value?.querySelector<HTMLInputElement>('[data-field="memo"] input')?.focus()
}

defineExpose({
  focusDescription: () => {
    root.value?.querySelector<HTMLInputElement>('[data-field="description"] input')?.focus()
  },
  /** Focuses the amount with its text selected, to type over it (§6.3). */
  focusAmount: () => {
    const input = root.value?.querySelector<HTMLInputElement>('[data-field="amount"] input')
    input?.focus()
    input?.select()
  },
})
</script>

<template>
  <div ref="root" class="entry-fields">
    <OField :label="t('register.column.date')" class="entry-fields__date">
      <ODateInput
        :model-value="form.date"
        :label="t('register.column.date')"
        @update:model-value="(d) => d !== null && update({ date: d }, 'date')"
      />
    </OField>
    <OField v-if="showNumber" :label="t('register.column.number')" class="entry-fields__number">
      <OTextInput
        :model-value="form.number"
        @update:model-value="(v) => update({ number: v }, 'number')"
      />
    </OField>
    <OField
      v-if="register.placeholder"
      :label="t('register.column.account')"
      v-bind="errorOf('account')"
    >
      <OCombobox
        :model-value="form.account"
        :label="t('register.column.account')"
        :options="accountOptions"
        @update:model-value="(a) => update({ account: a })"
      />
    </OField>
    <OField
      :label="t('register.column.description')"
      data-field="description"
      v-bind="pausedHint ? { hint: pausedHint } : {}"
    >
      <OCombobox
        v-if="quickFill"
        :model-value="form.description"
        :label="t('register.column.description')"
        :options="descriptionOptions"
        free-text
        @update:model-value="(v) => update({ description: v ?? '' })"
        @pick="(v) => emit('pick', v)"
      />
      <OTextInput
        v-else
        :model-value="form.description"
        @update:model-value="(v) => update({ description: v })"
      />
    </OField>
    <OField
      v-if="splitting === null"
      data-field="category"
      :label="t(expert ? 'register.column.transfer.expert' : 'register.column.category')"
      v-bind="errorOf('category')"
    >
      <OCombobox
        :model-value="line?.account ?? null"
        :label="t(expert ? 'register.column.transfer.expert' : 'register.column.category')"
        :options="categories"
        :create="(q: string) => categoryActions(q, categories, (k, p) => t(k, p ?? {}))"
        @update:model-value="(a) => updateLine({ account: a, convertedTouched: false }, 'category')"
        @create="(id, q) => emit('createCategory', id as CreateCategory, q)"
      />
    </OField>
    <EntryAmountField
      v-if="splitting !== 'expert'"
      data-field="amount"
      :model-value="form.total"
      :commodity="own"
      :register="register"
      :expert="expert"
      :label="t('register.entry.field.amount')"
      :error="err('amount')"
      :hint="warning === null ? undefined : t(warning)"
      @update:model-value="(a) => update({ total: a })"
      @touched="update({}, 'amount')"
    />
    <ConvertedField
      v-if="splitting !== 'expert' && ownConverted && currency && ownCommodity"
      :commodity="currency"
      :other="ownCommodity"
      :date="form.date"
      :source="form.total.magnitude"
      :model-value="form.totalConverted"
      :touched="form.totalConvertedTouched"
      :error="err('totalConverted')"
      @update:model-value="(v) => update({ totalConverted: v })"
      @update:touched="(v) => update({ totalConvertedTouched: v })"
    />
    <ConvertedField
      v-else-if="splitting === null && line && lineCommodity && currency"
      :key="lineCommodity.id"
      :commodity="lineCommodity"
      :other="currency"
      :date="form.date"
      :source="form.total.magnitude"
      :model-value="line.converted"
      :touched="line.convertedTouched"
      :error="err(`converted:${line.key}`)"
      @update:model-value="(v) => updateLine({ converted: v })"
      @update:touched="(v) => updateLine({ convertedTouched: v })"
    />
    <OButton
      v-if="splitting === null"
      variant="secondary"
      :title="expert ? undefined : t('register.split.open_description')"
      @click="emit('split')"
      >{{ t(expert ? 'register.split.open_expert.expert' : 'register.split.open') }}</OButton
    >
    <template v-if="splitting === 'expert'" />
    <OField v-else-if="showNote" :label="t('register.entry.field.memo')" data-field="memo">
      <OTextInput
        :model-value="form.memo"
        @update:model-value="(v) => update({ memo: v }, 'memo')"
      />
    </OField>
    <OButton v-else variant="ghost" @click="openNote">{{ t('register.entry.add_note') }}</OButton>
  </div>
</template>

<style scoped>
.entry-fields {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: var(--o-space-3);
}
</style>
