<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { KuduCashError } from '@/api/errors'
import type { AccountDto, CommodityDto, StartingBalanceRowDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import { localToday } from '@/api/queries'
import KAmountInput from '@/design-system/components/KAmountInput.vue'
import KButton from '@/design-system/components/KButton.vue'
import KCombobox from '@/design-system/components/KCombobox.vue'
import KDateInput from '@/design-system/components/KDateInput.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KField from '@/design-system/components/KField.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KSelect from '@/design-system/components/KSelect.vue'
import {
  applyTypedSign,
  defaultDirection,
  toStartingBalance,
  typeOf,
  type AssetDebtType,
  type Direction,
} from '@/features/accounts/account-types'
import { commodityView } from '@/i18n/format/commodity'

/** Edit or add one starting balance (FEAT-ACCOUNTS 4.4). */
const props = defineProps<{
  /** Edit: the row; Add: null. */
  row: StartingBalanceRowDto | null
  /** Edit: the row's account; Add: the accounts that may get one. */
  accounts: readonly AccountDto[]
  commodities: ReadonlyMap<string, CommodityDto>
  save: (account: AccountDto, amount: string, asOf: string) => Promise<void>
}>()
const emit = defineEmits<{ close: [] }>()
const i18n = useI18n()
const { t } = i18n

const accountId = ref<string | null>(props.row?.account ?? null)
const account = computed(() => props.accounts.find((a) => a.id === accountId.value) ?? null)
const type = computed(() => {
  const a = account.value
  const found = a ? typeOf(a.class, a.kind) : null
  return found && found.directions !== null ? (found as AssetDebtType) : null
})
// The stored amount is in plain sign: its sign picks the direction label (plan decision 4).
const negative = props.row?.amount.startsWith('-') ?? false
const amount = ref<string | null>(props.row ? props.row.amount.replace(/^-/, '') : null)
const direction = ref<Direction>(
  props.row ? (negative ? 'minus' : 'plus') : type.value ? defaultDirection(type.value) : 'plus',
)
const asOf = ref(props.row?.date ?? localToday())
// A typed minus moves onto the direction, as in the register (FEAT-REGISTER 4.1 §3). After
// the render, so the amount field sees the signed value and then the magnitude: a change.
watch(
  amount,
  (value) => {
    const typed = applyTypedSign(value, direction.value)
    if (typed.amount === value) return
    amount.value = typed.amount
    direction.value = typed.direction
  },
  { flush: 'post' },
)
const valid = ref(true)
const error = ref<string | null>(null)
const pending = ref(false)

const open = computed({
  get: () => true,
  set: (v: boolean) => {
    if (!v) emit('close')
  },
})
const title = computed(() =>
  props.row && account.value
    ? t('settings.starting_balances.edit_title', { name: account.value.name })
    : t('settings.starting_balances.add_title'),
)
const accountOptions = computed(() => props.accounts.map((a) => ({ value: a.id, label: a.name })))
const directionOptions = computed(() => {
  const set = type.value?.directions ?? 'asset'
  return [
    { value: 'plus' as const, label: t(`direction.${set}.plus`) },
    { value: 'minus' as const, label: t(`direction.${set}.minus`) },
  ]
})
const view = computed(() => {
  const c = account.value ? props.commodities.get(account.value.commodity) : undefined
  return c ? commodityView(c) : null
})
function chooseAccount(id: string | null): void {
  accountId.value = id
  if (!props.row && type.value) direction.value = defaultDirection(type.value)
}

async function submit(): Promise<void> {
  const a = account.value
  if (pending.value || !a || !valid.value) return
  error.value = null
  pending.value = true
  try {
    // Empty or zero sends 0: on an edit the core removes the transaction (§4.3, decision 4).
    await props.save(a, toStartingBalance(amount.value, direction.value) ?? '0', asOf.value)
    emit('close')
  } catch (e) {
    error.value = presentError(
      KuduCashError.from(e),
      (k, p) => t(k, p ?? {}),
      (k) => i18n.te(k),
    ).message
  } finally {
    pending.value = false
  }
}
</script>

<template>
  <KDialog v-model:open="open" :title="title">
    <form class="starting-dialog" novalidate @submit.prevent="submit">
      <KField v-if="!row" :label="t('settings.starting_balances.account')">
        <KCombobox
          :model-value="accountId"
          :options="accountOptions"
          :label="t('settings.starting_balances.account')"
          @update:model-value="chooseAccount"
        />
      </KField>
      <!-- The amount's format needs the account's currency, so it waits for the account. -->
      <template v-if="account && view">
        <KField :label="t('accounts.dialog.starting_balance')">
          <div class="starting-dialog__balance">
            <KAmountInput v-model="amount" :commodity="view" @update:valid="valid = $event" />
            <KSelect
              v-model="direction"
              :options="directionOptions"
              :label="t('accounts.dialog.direction')"
            />
          </div>
        </KField>
        <KField :label="t('accounts.dialog.as_of')">
          <KDateInput
            :model-value="asOf"
            :label="t('accounts.dialog.as_of')"
            @update:model-value="asOf = $event ?? localToday()"
          />
        </KField>
      </template>
      <div aria-live="polite">
        <KInlineMessage v-if="error" tone="danger">{{ error }}</KInlineMessage>
      </div>
      <footer class="starting-dialog__footer">
        <KButton @click="emit('close')">{{ t('accounts.dialog.cancel') }}</KButton>
        <KButton variant="primary" type="submit" :pending="pending" :disabled="!account">
          {{ row ? t('accounts.dialog.save') : t('settings.starting_balances.add') }}
        </KButton>
      </footer>
    </form>
  </KDialog>
</template>

<style scoped>
.starting-dialog {
  display: flex;
  flex-direction: column;
  gap: var(--k-gap-stack);
}
.starting-dialog__balance {
  display: flex;
  flex-wrap: wrap;
  gap: var(--k-space-3);
}
.starting-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
}
</style>
