<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AccountDto, CommodityDto } from '@/api/generated/types'
import OButton from '@/design-system/components/OButton.vue'
import OCombobox from '@/design-system/components/OCombobox.vue'
import ODateInput from '@/design-system/components/ODateInput.vue'
import OField from '@/design-system/components/OField.vue'
import OTextInput from '@/design-system/components/OTextInput.vue'
import { commodityView, type CommodityView } from '@/i18n/format/commodity'
import type { UiLanguage } from '@/i18n/locale'
import ConvertedField from './ConvertedField.vue'
import EntryAmountField from './EntryAmountField.vue'
import {
  touch,
  type EntryFormState,
  type FieldError,
  type LineState,
  type Touched,
} from './entry-form'
import { categoryOptions, scopeAccountOptions } from './entry-options'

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
  currency: CommodityDto | undefined
  security: boolean
  needsConverted: (account: string) => boolean
}>()
const emit = defineEmits<{ 'update:form': [form: EntryFormState] }>()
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
 * The form with the changes emitted since the parent last passed it down: one keystroke can
 * emit twice (typed-into, then the value), and the second must not undo the first.
 */
let latest: EntryFormState | null = null
watch(
  () => props.form,
  () => {
    latest = null
  },
)
function update(patch: Partial<EntryFormState>, touched?: Touched) {
  const merged = { ...(latest ?? props.form), ...patch }
  const next = touched === undefined ? merged : touch(merged, touched)
  latest = next
  emit('update:form', next)
}
const line = computed<LineState | undefined>(() => props.form.lines[0])
function updateLine(patch: Partial<LineState>, touched?: Touched) {
  const lines = (latest ?? props.form).lines
  const first = lines[0]
  if (first === undefined) return
  update({ lines: [{ ...first, ...patch }, ...lines.slice(1)] }, touched)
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
const registerCommodity = computed(() => props.commodityOf(props.register.id))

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
    <OField :label="t('register.column.description')" data-field="description">
      <OTextInput
        :model-value="form.description"
        @update:model-value="(v) => update({ description: v })"
      />
    </OField>
    <OField
      :label="t(expert ? 'register.column.transfer.expert' : 'register.column.category')"
      v-bind="errorOf('category')"
    >
      <OCombobox
        :model-value="line?.account ?? null"
        :label="t(expert ? 'register.column.transfer.expert' : 'register.column.category')"
        :options="categories"
        @update:model-value="(a) => updateLine({ account: a, convertedTouched: false }, 'category')"
      />
    </OField>
    <EntryAmountField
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
      v-if="security && currency && registerCommodity"
      :commodity="currency"
      :other="registerCommodity"
      :date="form.date"
      :source="form.total.magnitude"
      :model-value="form.totalConverted"
      :touched="form.totalConvertedTouched"
      :error="err('totalConverted')"
      @update:model-value="(v) => update({ totalConverted: v })"
      @update:touched="(v) => update({ totalConvertedTouched: v })"
    />
    <ConvertedField
      v-else-if="line && lineCommodity && currency"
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
    <OField v-if="showNote" :label="t('register.entry.field.memo')" data-field="memo">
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
