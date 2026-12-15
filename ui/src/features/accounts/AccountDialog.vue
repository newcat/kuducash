<script setup lang="ts">
import { useQuery } from '@tanstack/vue-query'
import { computed, nextTick, onBeforeUnmount, ref, useId, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type {
  AccountClassDto,
  AccountDto,
  AccountKindDto,
  CommodityDto,
  CommodityChoiceDto,
} from '@/api/generated/types'
import { presentError } from '@/api/present'
import { localToday, useAllAccounts, useAllCommodities } from '@/api/queries'
import KAmountInput from '@/design-system/components/KAmountInput.vue'
import KButton from '@/design-system/components/KButton.vue'
import KCheckbox from '@/design-system/components/KCheckbox.vue'
import KCombobox from '@/design-system/components/KCombobox.vue'
import KDateInput from '@/design-system/components/KDateInput.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KField from '@/design-system/components/KField.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KSelect from '@/design-system/components/KSelect.vue'
import KTextInput from '@/design-system/components/KTextInput.vue'
import type { ComboOption } from '@/design-system/components/menu'
import { currencyOptions } from '@/features/book/create/currencies'
import { commodityView, type CommodityView } from '@/i18n/format/commodity'
import { buildTree, flattenVisible } from '@/shell/tree'
import { usePrefsStore } from '@/stores/prefs'
import { debounce } from '@/lib/debounce'
import {
  allowsSecurity,
  chooseClassKind,
  chooseType,
  CLASSES,
  initialForm,
  KINDS,
  toDraft,
  toStartingBalanceDto,
  toUpdated,
  type AccountForm,
} from './account-form'
import { ACCOUNT_TYPES, applyTypedSign } from './account-types'
import type { AccountActions } from './actions'
import SecurityDialog from './SecurityDialog.vue'

/** Add / Edit account (FEAT-ACCOUNTS 2): a short-form dialog. */
const props = defineProps<{
  mode: 'create' | 'edit'
  /** Edit: the account. */
  accountId?: string
  /** Create: start inside this account, or as a category. */
  parentId?: string | null
  category?: boolean
  /** Create: the name typed where the dialog was opened from. */
  name?: string
  /** Create from an entry: return there with the new account (FEAT-ACCOUNTS 2.4). */
  returnTo?: 'entry' | null
  defaultCurrency: string
  actions: AccountActions
}>()
const emit = defineEmits<{ close: []; created: [id: string] }>()

const i18n = useI18n()
const { t } = i18n
const client = useClient()
const prefs = usePrefsStore()
const accountsQ = useAllAccounts()
const commoditiesQ = useAllCommodities()
const accounts = computed(() => accountsQ.data.value ?? [])
const byId = computed(() => new Map(accounts.value.map((a) => [a.id, a])))
const commodities = computed(() => commoditiesQ.data.value ?? [])
const expert = computed(() => prefs.prefs.expert)

const csvId = useId()
const editing = computed<AccountDto | null>(() =>
  props.mode === 'edit' && props.accountId ? (byId.value.get(props.accountId) ?? null) : null,
)
const form = ref<AccountForm>(
  initialForm({
    mode: props.mode,
    ...(editing.value ? { account: editing.value } : {}),
    ...(props.parentId && byId.value.get(props.parentId)
      ? { parent: byId.value.get(props.parentId) as AccountDto }
      : {}),
    category: props.category,
    defaultCurrency: props.defaultCurrency,
  }),
)
/** Expert only: an account that has a saved CSV layout can forget it (FEAT-IMPORT-CSV 5.3). */
const showCsvLayout = computed(
  () => expert.value && editing.value?.csv_layout_saved === true && !form.value.forgetCsvLayout,
)
if (props.mode === 'create' && props.name) form.value = { ...form.value, name: props.name }
const open = computed({
  get: () => true,
  set: (v: boolean) => {
    if (!v) emit('close')
  },
})
const title = computed(() =>
  props.mode === 'edit'
    ? t('accounts.dialog.edit_title')
    : props.category
      ? t('accounts.dialog.add_category_title')
      : t('accounts.dialog.add_title'),
)
const submitLabel = computed(() =>
  props.mode === 'edit'
    ? t('accounts.dialog.save')
    : props.category
      ? t('accounts.dialog.add_category_title')
      : t('accounts.dialog.add_title'),
)

// What the core says about the edited account: the disabled fields explain themselves (§2.3).
const usage = useQuery({
  queryKey: ['account_usage', props.accountId ?? ''] as const,
  queryFn: () => client.call('account_usage', { id: props.accountId ?? '', today: localToday() }),
  enabled: props.mode === 'edit',
})
const hasTransactions = computed(() => (usage.data.value?.transactions ?? 0) > 0)
const hasChildren = computed(() => (usage.data.value?.children ?? 0) > 0)
// Valid new parents of an edited account; the core leaves out itself and its descendants.
const parentTargets = useQuery({
  queryKey: ['account_targets', props.accountId ?? '', 'parent'] as const,
  queryFn: () => client.call('account_targets', { id: props.accountId ?? '', purpose: 'parent' }),
  enabled: props.mode === 'edit',
})

/** In Edit, a class change needs no children and no parent (DOM-ACCOUNT rules 5 and 9). */
const classLocked = computed(
  () => props.mode === 'edit' && (hasChildren.value || form.value.parent !== null),
)
const typeHint = computed(() => {
  if (!classLocked.value) return undefined
  return hasChildren.value ? t('accounts.dialog.type_children') : t('accounts.dialog.type_parent')
})

// Type (plain) or Class and Kind (expert), §1.
const typeOptions = computed(() =>
  (classLocked.value ? ACCOUNT_TYPES.filter((a) => a.class === form.value.cls) : ACCOUNT_TYPES).map(
    (a) => ({ value: a.key, label: t(`account_type.${a.key}`) }),
  ),
)
const classOptions = computed(() =>
  (classLocked.value ? CLASSES.filter((c) => c === form.value.cls) : CLASSES).map((c) => ({
    value: c,
    label: t(`accounts.class.${c}.expert`),
  })),
)
const kindOptions = computed(() =>
  KINDS[form.value.cls].map((k) => ({ value: k, label: t(`accounts.kind.${k}.expert`) })),
)
const parentResetFrom = ref<string | null>(null)
function apply(r: { form: AccountForm; parentReset: boolean }, oldParent: string | null): void {
  form.value = r.form
  parentResetFrom.value = r.parentReset ? (byId.value.get(oldParent ?? '')?.name ?? null) : null
  fixCurrency()
}
function setType(key: string): void {
  const type = ACCOUNT_TYPES.find((a) => a.key === key)
  if (type) apply(chooseType(form.value, type, accounts.value), form.value.parent)
}
function setClass(cls: AccountClassDto): void {
  apply(
    chooseClassKind(form.value, cls, KINDS[cls][0] ?? 'other', accounts.value),
    form.value.parent,
  )
}
function setKind(kind: AccountKindDto): void {
  apply(chooseClassKind(form.value, form.value.cls, kind, accounts.value), form.value.parent)
}

// Inside: accounts of the same class (§2.2), in tree order and indented, plus "Top level".
const TOP = '__top'
const parentOptions = computed<ComboOption<string>[]>(() => {
  const tree = buildTree(accounts.value, {
    expert: true,
    showHidden: false,
    language: prefs.language,
  })
  const all = new Set(tree.byId.keys())
  const allowed = props.mode === 'edit' ? new Set(parentTargets.data.value ?? []) : null
  const nodes = flattenVisible(tree, all).filter(
    (n) =>
      n.class === form.value.cls &&
      n.kind !== 'opening_balance' &&
      (allowed === null || allowed.has(n.id) || n.id === form.value.parent),
  )
  return [
    { value: TOP, label: t('accounts.dialog.top_level') },
    ...nodes.map((n) => ({ value: n.id, label: n.name, depth: n.depth + 1 })),
  ]
})
const parentModel = computed<string | null>({
  get: () => form.value.parent ?? TOP,
  set: (v) => {
    const next = v === null || v === TOP ? null : v
    if (next === form.value.parent) return
    const parent = next === null ? null : (byId.value.get(next) ?? null)
    form.value = { ...form.value, parent: next }
    parentResetFrom.value = null
    // A parent of a new account suggests its commodity (§2.1).
    if (props.mode === 'create' && parent) {
      form.value = { ...form.value, currency: { kind: 'existing', id: parent.commodity } }
      fixCurrency()
    }
  },
})

// Currency: the book's currencies, securities where the kind allows them (DOM-ACCOUNT rule 3),
// and, when creating, every other ISO currency.
const encode = (c: CommodityChoiceDto) => (c.kind === 'existing' ? `e:${c.id}` : `c:${c.code}`)
const decode = (v: string): CommodityChoiceDto =>
  v.startsWith('e:') ? { kind: 'existing', id: v.slice(2) } : { kind: 'currency', code: v.slice(2) }
const securityAllowed = computed(() => allowsSecurity(form.value.kind))
const currencyChoices = computed<ComboOption<string>[]>(() => {
  const own = commodities.value.filter((c) => c.is_currency || securityAllowed.value)
  const ownCodes = new Set(commodities.value.filter((c) => c.is_currency).map((c) => c.symbol))
  const label = (c: CommodityDto) => `${c.symbol} — ${c.name}`
  const existing = own.map((c) => ({
    value: `e:${c.id}`,
    label: label(c),
    ...(c.is_currency ? {} : { hint: c.namespace }),
  }))
  if (props.mode === 'edit') return existing
  const iso = currencyOptions(prefs.language)
    .filter((o) => !ownCodes.has(o.value))
    .map((o) => ({ ...o, value: `c:${o.value}` }))
  return [...existing, ...iso]
})
const currencyModel = computed<string | null>({
  get: () => encode(form.value.currency),
  set: (v) => {
    if (v !== null) form.value = { ...form.value, currency: decode(v) }
  },
})
/** A kind that needs a currency drops a chosen security for the book's default currency. */
function fixCurrency(): void {
  const c = form.value.currency
  if (c.kind !== 'existing' || securityAllowed.value) return
  const commodity = commodities.value.find((x) => x.id === c.id)
  if (commodity && !commodity.is_currency)
    form.value = { ...form.value, currency: { kind: 'existing', id: props.defaultCurrency } }
}
const chosenCommodity = computed<CommodityDto | null>(() => {
  const c = form.value.currency
  return c.kind === 'existing' ? (commodities.value.find((x) => x.id === c.id) ?? null) : null
})
const currencyView = computed<CommodityView>(() => {
  const c = form.value.currency
  if (c.kind === 'currency') return { kind: 'currency', code: c.code, scale: 2 }
  return chosenCommodity.value
    ? commodityView(chosenCommodity.value)
    : { kind: 'currency', code: '', scale: 2 }
})

// Starting balance (§4): creating an Asset or Liability in a currency (plan decision 2).
const showStarting = computed(
  () =>
    props.mode === 'create' &&
    (form.value.cls === 'asset' || form.value.cls === 'liability') &&
    (form.value.currency.kind === 'currency' || chosenCommodity.value?.is_currency === true),
)
const startingValid = ref(true)
// A typed minus moves onto the direction, as in the register (FEAT-REGISTER 4.1 §3). After
// the render, so the amount field sees the signed value and then the magnitude: a change.
watch(
  () => form.value.startingAmount,
  (amount) => {
    const typed = applyTypedSign(amount, form.value.direction)
    if (typed.amount === amount) return
    form.value.startingAmount = typed.amount
    form.value.direction = typed.direction
  },
  { flush: 'post' },
)
const directionOptions = computed(() => {
  const set = ACCOUNT_TYPES.find((a) => a.key === form.value.typeKey)?.directions ?? 'asset'
  return [
    { value: 'plus' as const, label: t(`direction.${set}.plus`) },
    { value: 'minus' as const, label: t(`direction.${set}.minus`) },
  ]
})

// Duplicate check while typing (§2.1): the core compares names (plan decision 6).
const taken = ref<string | null>(null)
const checkName = debounce((name: string, parent: string | null) => {
  void client
    .call(
      'account_name_free',
      { parent, name, except: props.accountId ?? null },
      { background: true },
    )
    .then((free) => {
      if (!free && form.value.name.trim() === name && form.value.parent === parent)
        taken.value = name
    })
    .catch(() => undefined)
}, 150)
watch(
  () => [form.value.name.trim(), form.value.parent] as const,
  ([name, parent]) => {
    checkName.cancel()
    taken.value = null
    if (name !== '') checkName(name, parent)
  },
)
onBeforeUnmount(() => {
  checkName.cancel()
})

const nameError = ref<string | null>(null)
const error = ref<string | null>(null)
const nameFieldError = computed(
  () =>
    nameError.value ??
    (taken.value ? t('accounts.dialog.name_taken', { name: taken.value }) : null),
)
watch(
  () => form.value.name,
  () => {
    nameError.value = null
  },
)

// Edit opens More when one of its fields has a value, so nothing stored is out of sight.
const moreOpen = ref(
  form.value.code !== '' || form.value.description !== '' || form.value.notes !== '',
)
const pending = ref(false)
const root = useTemplateRef<HTMLElement>('root')
const NAME_CODES = new Set(['account.duplicate_name', 'account.invalid_name'])

async function submit(): Promise<void> {
  if (pending.value) return
  error.value = null
  if (form.value.name.trim() === '') {
    nameError.value = t('accounts.dialog.name_missing')
    await focusInvalid()
    return
  }
  if (showStarting.value && !startingValid.value) {
    await focusInvalid()
    return
  }
  pending.value = true
  try {
    if (props.mode === 'edit' && editing.value) {
      await props.actions.update(toUpdated(form.value, editing.value))
    } else {
      const starting = showStarting.value
        ? toStartingBalanceDto(form.value, {
            account_name: t('setup.accounts.starting_balances'),
            description: t('setup.accounts.starting_balance'),
          })
        : null
      const done = await props.actions.create(toDraft(form.value), starting, {
        open: props.returnTo !== 'entry',
      })
      emit('created', done.id)
    }
    emit('close')
  } catch (e) {
    const err = KuduCashError.from(e)
    const message = presentError(
      err,
      (k, p) => t(k, p ?? {}),
      (k) => i18n.te(k),
    ).message
    if (NAME_CODES.has(err.code)) {
      nameError.value = message
      await focusInvalid()
    } else {
      error.value = message
    }
  } finally {
    pending.value = false
  }
}
async function focusInvalid(): Promise<void> {
  await nextTick()
  root.value?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus()
}

// Expert: "Add security…" in the Currency field (Out of scope note; resolved question 5).
const addingSecurity = ref(false)
function securityCreated(c: CommodityDto): void {
  addingSecurity.value = false
  form.value = { ...form.value, currency: { kind: 'existing', id: c.id } }
}

const optional = (s: string | undefined) => (s ? { hint: s } : {})
</script>

<template>
  <KDialog v-model:open="open" :title="title">
    <form ref="root" class="account-dialog" novalidate @submit.prevent="submit">
      <KField
        :label="t('accounts.dialog.name')"
        v-bind="nameFieldError ? { error: nameFieldError } : {}"
      >
        <KTextInput v-model="form.name" />
      </KField>
      <template v-if="expert">
        <KField :label="t('accounts.dialog.class.expert')" v-bind="optional(typeHint)">
          <KSelect
            :model-value="form.cls"
            :options="classOptions"
            :label="t('accounts.dialog.class.expert')"
            @update:model-value="setClass"
          />
        </KField>
        <KField :label="t('accounts.dialog.kind.expert')">
          <KSelect
            :model-value="form.kind"
            :options="kindOptions"
            :label="t('accounts.dialog.kind.expert')"
            @update:model-value="setKind"
          />
        </KField>
      </template>
      <KField v-else :label="t('accounts.dialog.type')" v-bind="optional(typeHint)">
        <KSelect
          :model-value="form.typeKey ?? ''"
          :options="typeOptions"
          :label="t('accounts.dialog.type')"
          @update:model-value="setType"
        />
      </KField>
      <KField
        :label="t('accounts.dialog.inside')"
        v-bind="
          optional(
            parentResetFrom ? t('accounts.dialog.parent_reset', { parent: parentResetFrom }) : '',
          )
        "
      >
        <KCombobox
          v-model="parentModel"
          :options="parentOptions"
          :label="t('accounts.dialog.inside')"
        />
      </KField>
      <KField
        :label="t('accounts.dialog.currency')"
        v-bind="optional(hasTransactions ? t('accounts.dialog.currency_locked') : '')"
      >
        <KCombobox
          v-model="currencyModel"
          :options="currencyChoices"
          :label="t('accounts.dialog.currency')"
          :disabled="hasTransactions"
        />
        <div v-if="expert && securityAllowed && !hasTransactions">
          <KButton @click="addingSecurity = true">{{ t('accounts.dialog.add_security') }}</KButton>
        </div>
      </KField>
      <div v-if="showStarting" class="account-dialog__row">
        <KField :label="t('accounts.dialog.starting_balance')">
          <div class="account-dialog__balance">
            <KAmountInput
              v-model="form.startingAmount"
              :commodity="currencyView"
              @update:valid="startingValid = $event"
            />
            <KSelect
              v-model="form.direction"
              :options="directionOptions"
              :label="t('accounts.dialog.direction')"
            />
          </div>
        </KField>
        <KField :label="t('accounts.dialog.as_of')">
          <KDateInput
            :model-value="form.asOf"
            :label="t('accounts.dialog.as_of')"
            @update:model-value="form.asOf = $event ?? localToday()"
          />
        </KField>
      </div>
      <div>
        <KCheckbox
          v-model="form.placeholder"
          :label="t('accounts.dialog.group')"
          :disabled="hasTransactions"
        />
        <p v-if="hasTransactions" class="account-dialog__hint">
          {{ t('accounts.dialog.group_locked') }}
        </p>
      </div>
      <div class="account-dialog__more">
        <!-- Plain mode keeps the optional fields behind "More" (§2.1); expert shows them. -->
        <div v-if="!expert">
          <KButton variant="ghost" :aria-expanded="moreOpen" @click="moreOpen = !moreOpen">
            {{ t('accounts.dialog.more') }}
          </KButton>
        </div>
        <template v-if="expert || moreOpen">
          <KField :label="t('accounts.dialog.code')">
            <KTextInput v-model="form.code" />
          </KField>
          <KField :label="t('accounts.dialog.description')">
            <KTextInput v-model="form.description" />
          </KField>
          <KField :label="t('accounts.dialog.notes')">
            <KTextInput v-model="form.notes" />
          </KField>
          <KField v-if="expert" :label="t('accounts.dialog.statement_ref')">
            <KTextInput v-model="form.statementRef" maxlength="64" />
          </KField>
          <div
            v-if="showCsvLayout"
            class="account-dialog__csv"
            role="group"
            :aria-labelledby="csvId"
          >
            <span :id="csvId" class="account-dialog__csv-label">{{
              t('accounts.dialog.csv_layout')
            }}</span>
            <span>{{ t('accounts.dialog.csv_layout_saved') }}</span>
            <KButton @click="form.forgetCsvLayout = true">{{
              t('accounts.dialog.forget_csv_layout')
            }}</KButton>
          </div>
        </template>
      </div>
      <KCheckbox
        v-if="mode === 'edit'"
        v-model="form.hidden"
        :label="t('accounts.dialog.hidden')"
      />
      <div aria-live="polite">
        <KInlineMessage v-if="error" tone="danger">{{ error }}</KInlineMessage>
      </div>
      <footer class="account-dialog__footer">
        <KButton @click="emit('close')">{{ t('accounts.dialog.cancel') }}</KButton>
        <KButton variant="primary" type="submit" :pending="pending">{{ submitLabel }}</KButton>
      </footer>
    </form>
  </KDialog>
  <SecurityDialog
    v-if="addingSecurity"
    @close="addingSecurity = false"
    @created="securityCreated"
  />
</template>

<style scoped>
.account-dialog__csv {
  display: flex;
  align-items: center;
  gap: var(--k-space-3);
}
.account-dialog__csv-label {
  font-weight: var(--k-weight-semibold);
}
.account-dialog {
  display: flex;
  flex-direction: column;
  gap: var(--k-gap-stack);
}
.account-dialog__row,
.account-dialog__balance {
  display: flex;
  flex-wrap: wrap;
  gap: var(--k-space-3);
  align-items: flex-end;
}
.account-dialog__hint {
  margin: 0;
  color: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
}
.account-dialog__more {
  display: flex;
  flex-direction: column;
  gap: var(--k-gap-stack);
}
.account-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
}
</style>
