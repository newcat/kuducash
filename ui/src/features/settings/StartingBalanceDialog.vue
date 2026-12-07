<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { OcashError } from '@/api/errors'
import type { AccountDto, CommodityDto, StartingBalanceRowDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import { localToday } from '@/api/queries'
import OAmountInput from '@/design-system/components/OAmountInput.vue'
import OButton from '@/design-system/components/OButton.vue'
import OCombobox from '@/design-system/components/OCombobox.vue'
import ODateInput from '@/design-system/components/ODateInput.vue'
import ODialog from '@/design-system/components/ODialog.vue'
import OField from '@/design-system/components/OField.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OSelect from '@/design-system/components/OSelect.vue'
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
      OcashError.from(e),
      (k, p) => t(k, p ?? {}),
      (k) => i18n.te(k),
    ).message
  } finally {
    pending.value = false
  }
}
</script>

<template>
  <ODialog v-model:open="open" :title="title">
    <form class="starting-dialog" novalidate @submit.prevent="submit">
      <OField v-if="!row" :label="t('settings.starting_balances.account')">
        <OCombobox
          :model-value="accountId"
          :options="accountOptions"
          :label="t('settings.starting_balances.account')"
          @update:model-value="chooseAccount"
        />
      </OField>
      <!-- The amount's format needs the account's currency, so it waits for the account. -->
      <template v-if="account && view">
        <OField :label="t('accounts.dialog.starting_balance')">
          <div class="starting-dialog__balance">
            <OAmountInput v-model="amount" :commodity="view" @update:valid="valid = $event" />
            <OSelect
              v-model="direction"
              :options="directionOptions"
              :label="t('accounts.dialog.direction')"
            />
          </div>
        </OField>
        <OField :label="t('accounts.dialog.as_of')">
          <ODateInput
            :model-value="asOf"
            :label="t('accounts.dialog.as_of')"
            @update:model-value="asOf = $event ?? localToday()"
          />
        </OField>
      </template>
      <div aria-live="polite">
        <OInlineMessage v-if="error" tone="danger">{{ error }}</OInlineMessage>
      </div>
      <footer class="starting-dialog__footer">
        <OButton @click="emit('close')">{{ t('accounts.dialog.cancel') }}</OButton>
        <OButton variant="primary" type="submit" :pending="pending" :disabled="!account">
          {{ row ? t('accounts.dialog.save') : t('settings.starting_balances.add') }}
        </OButton>
      </footer>
    </form>
  </ODialog>
</template>

<style scoped>
.starting-dialog {
  display: flex;
  flex-direction: column;
  gap: var(--o-gap-stack);
}
.starting-dialog__balance {
  display: flex;
  flex-wrap: wrap;
  gap: var(--o-space-3);
}
.starting-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--o-space-3);
}
</style>
