<script setup lang="ts">
import { useQueryClient } from '@tanstack/vue-query'
import { computed, nextTick, onBeforeUnmount, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type {
  CommodityDto,
  CreatedSecurityDto,
  ScaleBlockerDto,
  SecurityDraftDto,
} from '@/api/generated/types'
import { presentError } from '@/api/present'
import { useAllAccounts, useAllCommodities, useKuduCashMutation } from '@/api/queries'
import KButton from '@/design-system/components/KButton.vue'
import KCheckbox from '@/design-system/components/KCheckbox.vue'
import KCombobox from '@/design-system/components/KCombobox.vue'
import KDate from '@/design-system/components/KDate.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KField from '@/design-system/components/KField.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KTextInput from '@/design-system/components/KTextInput.vue'
import type { ComboOption } from '@/design-system/components/menu'
import { debounce } from '@/lib/debounce'
import { buildTree, flattenVisible } from '@/shell/tree'
import { usePrefsStore } from '@/stores/prefs'
import {
  defaultParent,
  emptyForm,
  fieldOfError,
  formErrors,
  formOf,
  sameIsin,
  sameSymbol,
  toDraft,
  type SecurityField,
  type SecurityForm,
} from './security-form'

/**
 * Add security, or Edit security when `security` is given (FEAT-COMMODITIES 2 and 4). It
 * writes and emits; where to go from there is its host's business.
 */
const props = defineProps<{
  security?: CommodityDto
  /** Adding: offer the account that tracks the security (§2.5). */
  withAccount: boolean
}>()
const emit = defineEmits<{
  close: []
  created: [result: CreatedSecurityDto]
  saved: [security: CommodityDto]
}>()

const i18n = useI18n()
const { t } = i18n
const client = useClient()
const queryClient = useQueryClient()
const prefs = usePrefsStore()
const accountsQ = useAllAccounts()
const commoditiesQ = useAllCommodities()
const accounts = computed(() => accountsQ.data.value ?? [])
const commodities = computed(() => commoditiesQ.data.value ?? [])

const form = ref<SecurityForm>(props.security ? formOf(props.security) : emptyForm())
const open = computed({
  get: () => true,
  set: (v: boolean) => {
    if (!v) emit('close')
  },
})
const title = computed(() =>
  t(props.security ? 'securities.form.edit_title' : 'securities.form.add_title'),
)
const submitLabel = computed(() =>
  t(props.security ? 'securities.form.save' : 'securities.form.add_title'),
)

// Exchange and decimal places stay behind "More" in plain mode (§2.2).
const expert = computed(() => prefs.prefs.expert)
const moreOpen = ref(false)

// The account that tracks the security (§2.5).
const offersAccount = computed(() => props.withAccount && !props.security)
const ticked = ref(true)
const tracking = computed(() => offersAccount.value && ticked.value)
/** `null` while the account name follows Name. */
const ownName = ref<string | null>(null)
const accountName = computed({
  get: () => ownName.value ?? form.value.name,
  set: (v: string) => {
    ownName.value = v
  },
})

const TOP = '__top'
/** The Asset accounts in sidebar order. */
const parents = computed(() => {
  const tree = buildTree(accounts.value, {
    expert: true,
    showHidden: false,
    language: prefs.language,
  })
  return flattenVisible(tree, new Set(tree.byId.keys())).filter((n) => n.class === 'asset')
})
const parentOptions = computed<ComboOption<string>[]>(() => [
  { value: TOP, label: t('accounts.dialog.top_level') },
  ...parents.value.map((n) => ({ value: n.id, label: n.name, depth: n.depth + 1 })),
])
/** `undefined` until the user chooses: the default follows the accounts as they load. */
const chosenParent = ref<string | null>()
const parent = computed(() =>
  chosenParent.value === undefined
    ? defaultParent(
        accounts.value,
        parents.value.map((n) => n.id),
      )
    : chosenParent.value,
)
const parentModel = computed<string | null>({
  get: () => parent.value ?? TOP,
  set: (v) => {
    chosenParent.value = v === null || v === TOP ? null : v
  },
})

// Duplicate check while typing, as in the account dialog (FEAT-ACCOUNTS 2.1).
const taken = ref<string | null>(null)
const checkName = debounce((name: string, inside: string | null) => {
  void client
    .call('account_name_free', { parent: inside, name, except: null }, { background: true })
    .then((free) => {
      if (!free && accountName.value.trim() === name && parent.value === inside) taken.value = name
    })
    .catch(() => undefined)
}, 150)
watch([() => (tracking.value ? accountName.value.trim() : ''), parent], ([name, inside]) => {
  checkName.cancel()
  taken.value = null
  if (name !== '') checkName(name, inside)
})
onBeforeUnmount(() => {
  checkName.cancel()
})

type Errors = Partial<Record<SecurityField, string | undefined>>
const errors = ref<Errors>({})
const error = ref<string | null>(null)
/** The first transactions that don't fit the lower decimal places (§4.3). */
const blockers = ref<ScaleBlockerDto[]>([])
const accountNameError = computed(
  () =>
    errors.value.accountName ??
    (taken.value ? t('accounts.dialog.name_taken', { name: taken.value }) : undefined),
)

/** A message goes away once what it is about changes. */
function clearOnChange(value: () => unknown, ...fields: SecurityField[]): void {
  watch(value, () => {
    for (const f of fields) errors.value[f] = undefined
  })
}
clearOnChange(() => form.value.name, 'name')
clearOnChange(() => form.value.isin, 'isin', 'symbol')
clearOnChange(() => form.value.symbol, 'symbol', 'isin')
clearOnChange(() => form.value.exchange, 'exchange', 'symbol')
clearOnChange(() => form.value.places, 'places')
clearOnChange(() => accountName.value, 'accountName')
clearOnChange(() => parent.value, 'accountName')
watch(
  () => form.value.places,
  () => {
    blockers.value = []
  },
)

// Saved: the refreshed list holds this very security, which is no one to warn about.
const saved = ref(false)
const isinClash = computed(() =>
  saved.value ? null : sameIsin(form.value.isin, commodities.value, props.security?.id ?? null),
)

const root = useTemplateRef<HTMLElement>('root')
async function showErrors(found: Errors): Promise<void> {
  errors.value = found
  if (found.exchange || found.places) moreOpen.value = true
  await nextTick()
  root.value?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus()
}

const create = useKuduCashMutation({
  mutationFn: (draft: SecurityDraftDto) =>
    client.call('create_security', {
      draft,
      account: tracking.value ? { name: accountName.value.trim(), parent: parent.value } : null,
    }),
})
const update = useKuduCashMutation({
  mutationFn: (v: { id: string; draft: SecurityDraftDto }) => client.call('update_security', v),
})
const pending = ref(false)

/** What the form says about an error of the core; `places` is the number it refused. */
async function messageOf(e: KuduCashError, places: number): Promise<string> {
  const plain = presentError(
    e,
    (k, p) => t(k, p ?? {}),
    (k) => i18n.te(k),
  ).message
  const except = props.security?.id ?? null
  if (e.code === 'money.duplicate_commodity') {
    const other = sameSymbol(form.value, commodities.value, except)
    return other
      ? t('securities.form.duplicate', { name: other.name, symbol: other.symbol })
      : plain
  }
  if (e.code === 'account.duplicate_name')
    return t('accounts.dialog.name_taken', { name: accountName.value.trim() })
  if (e.code === 'security.statement_needs_places') {
    const account = accounts.value.find((a) => a.id === e.params.account)
    return account ? t('securities.form.statement_places', { account: account.name }) : plain
  }
  if (e.code === 'money.scale_decrease_blocked' && except !== null) {
    const check = await client
      .call('security_scale_check', { id: except, scale: places })
      .catch(() => null)
    if (check && check.transactions > 0) {
      blockers.value = check.first
      const count = check.transactions
      return t('securities.form.blocked', { count }, count)
    }
  }
  return plain
}

async function submit(): Promise<void> {
  if (pending.value) return
  error.value = null
  errors.value = {}
  blockers.value = []
  const found: Errors = {}
  for (const [field, key] of Object.entries(formErrors(form.value)))
    found[field as SecurityField] = t(key)
  // An account name that still follows Name is reported at Name.
  if (tracking.value && ownName.value !== null && ownName.value.trim() === '')
    found.accountName = t('securities.form.name_missing')
  if (Object.keys(found).length > 0) {
    await showErrors(found)
    return
  }
  const draft = toDraft(form.value)
  if (props.security && JSON.stringify(draft) === JSON.stringify(toDraft(formOf(props.security)))) {
    emit('close')
    return
  }
  pending.value = true
  try {
    // A new security and its account show up in many views, so everything is refreshed. The
    // form stays pending after a success: its host closes it.
    if (props.security) {
      const done = await update.mutateAsync({ id: props.security.id, draft })
      saved.value = true
      await queryClient.invalidateQueries()
      emit('saved', done.security)
    } else {
      const done = await create.mutateAsync(draft)
      saved.value = true
      await queryClient.invalidateQueries()
      emit('created', done.value)
    }
  } catch (e) {
    const err = KuduCashError.from(e)
    const message = await messageOf(err, draft.scale)
    pending.value = false
    const field = fieldOfError(err.code)
    if (field === null || (field === 'accountName' && !tracking.value)) error.value = message
    else await showErrors({ [field]: message })
  }
}

const optional = (error: string | undefined) => (error ? { error } : {})
</script>

<template>
  <KDialog v-model:open="open" :title="title">
    <form ref="root" class="security-dialog" novalidate @submit.prevent="submit">
      <KField :label="t('securities.form.name')" v-bind="optional(errors.name)">
        <KTextInput v-model="form.name" />
      </KField>
      <div>
        <KField
          :label="t('securities.form.isin')"
          :hint="t('securities.form.isin_help')"
          v-bind="optional(errors.isin)"
        >
          <KTextInput v-model="form.isin" />
        </KField>
        <div aria-live="polite">
          <KInlineMessage v-if="isinClash" tone="warning" class="security-dialog__below">
            {{ t('securities.form.same_isin', { name: isinClash.name }) }}
          </KInlineMessage>
        </div>
      </div>
      <KField
        :label="t('securities.form.symbol')"
        :hint="t('securities.form.symbol_help')"
        v-bind="optional(errors.symbol)"
      >
        <KTextInput v-model="form.symbol" />
      </KField>
      <div v-if="!expert">
        <KButton variant="ghost" :aria-expanded="moreOpen" @click="moreOpen = !moreOpen">
          {{ t('accounts.dialog.more') }}
        </KButton>
      </div>
      <template v-if="expert || moreOpen">
        <KField :label="t('securities.form.exchange')" v-bind="optional(errors.exchange)">
          <KTextInput v-model="form.exchange" />
        </KField>
        <div>
          <KField
            :label="t('securities.form.places')"
            :hint="t('securities.form.places_help')"
            v-bind="optional(errors.places)"
          >
            <KTextInput v-model="form.places" />
          </KField>
          <div aria-live="polite">
            <ul v-if="blockers.length > 0" class="security-dialog__blockers">
              <li v-for="(b, i) in blockers" :key="i">
                <KDate :value="b.date" /> {{ b.description }}
              </li>
            </ul>
          </div>
        </div>
      </template>
      <template v-if="offersAccount">
        <div>
          <KCheckbox v-model="ticked" :label="t('securities.form.account')" />
          <p class="security-dialog__hint">{{ t('securities.form.account_help') }}</p>
        </div>
        <template v-if="ticked">
          <KField :label="t('securities.form.account_name')" v-bind="optional(accountNameError)">
            <KTextInput v-model="accountName" />
          </KField>
          <KField :label="t('accounts.dialog.inside')">
            <KCombobox
              v-model="parentModel"
              :options="parentOptions"
              :label="t('accounts.dialog.inside')"
            />
          </KField>
        </template>
      </template>
      <div aria-live="polite">
        <KInlineMessage v-if="error" tone="danger">{{ error }}</KInlineMessage>
      </div>
      <footer class="security-dialog__footer">
        <KButton @click="emit('close')">{{ t('accounts.dialog.cancel') }}</KButton>
        <KButton variant="primary" type="submit" :pending="pending">{{ submitLabel }}</KButton>
      </footer>
    </form>
  </KDialog>
</template>

<style scoped>
.security-dialog {
  display: flex;
  flex-direction: column;
  gap: var(--k-gap-stack);
}
.security-dialog__below {
  margin-block-start: var(--k-space-2);
}
.security-dialog__blockers {
  margin: var(--k-space-2) 0 0;
  padding-inline-start: var(--k-space-5);
  font-size: var(--k-text-sm);
}
.security-dialog__hint {
  margin: var(--k-space-2) 0 0;
  color: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
}
.security-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
}
</style>
