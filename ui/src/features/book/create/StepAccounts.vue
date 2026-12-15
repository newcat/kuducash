<script setup lang="ts">
import { Trash2 } from '@lucide/vue'
import { computed, nextTick, onMounted, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import currencies from '@/api/generated/currencies.json'
import type { SetUpAccountRowDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import { localToday } from '@/api/queries'
import KAmountInput from '@/design-system/components/KAmountInput.vue'
import KButton from '@/design-system/components/KButton.vue'
import KCombobox from '@/design-system/components/KCombobox.vue'
import KField from '@/design-system/components/KField.vue'
import KIconButton from '@/design-system/components/KIconButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KSelect from '@/design-system/components/KSelect.vue'
import KTextInput from '@/design-system/components/KTextInput.vue'
import type { CommodityView } from '@/i18n/format/commodity'
import { parseCount } from '@/i18n/parse/count'
import { usePrefsStore } from '@/stores/prefs'
import {
  ASSET_DEBT_TYPES,
  accountType,
  applyTypedSign,
  defaultDirection,
  toStartingBalance,
} from '@/features/accounts/account-types'
import { currencyOptions } from './currencies'
import { duplicateRows, newRow, type AccountRow } from './rows'

/**
 * Step 3, "Your accounts" (FEAT-BOOK-CREATE 2): rows of accounts with today's balance,
 * created as one command.
 */
const props = defineProps<{ mainCurrency: string }>()
const rows = defineModel<AccountRow[]>('rows', { required: true })
// A typed minus moves onto the direction, as in the register (FEAT-REGISTER 4.1 §3). After
// the render, so the amount field sees the signed value and then the magnitude: a change.
watch(
  () => rows.value.map((r) => r.amount),
  () => {
    for (const row of rows.value) {
      const typed = applyTypedSign(row.amount, row.direction)
      if (typed.amount === row.amount) continue
      row.amount = typed.amount
      row.direction = typed.direction
    }
  },
  { flush: 'post' },
)
const emit = defineEmits<{ done: [created: boolean] }>()

const i18n = useI18n()
const { t } = i18n
const client = useClient()
const prefs = usePrefsStore()
const list = useTemplateRef<HTMLElement>('list')

const typeOptions = computed(() =>
  ASSET_DEBT_TYPES.map((a) => ({ value: a.key, label: t(`account_type.${a.key}`) })),
)
const currencyChoices = computed(() => currencyOptions(prefs.language))
const scales = new Map(currencies.map((c) => [c.code, c.minor_unit]))
const commodity = (code: string): CommodityView => ({
  kind: 'currency',
  code,
  scale: scales.get(code) ?? 2,
})
const directionOptions = (row: AccountRow) => {
  const set = accountType(row.type).directions
  return [
    { value: 'plus' as const, label: t(`direction.${set}.plus`) },
    { value: 'minus' as const, label: t(`direction.${set}.minus`) },
  ]
}

const pending = ref(false)
const error = ref<string | null>(null)
const rowErrors = ref(new Map<number, string>())

/** KField's `error`, only when there is one (exact optional props). */
function errorProps(row: AccountRow): { error: string } | Record<string, never> {
  const error = rowErrors.value.get(row.id)
  return error ? { error } : {}
}

function setType(row: AccountRow, type: string): void {
  row.type = type
  row.direction = defaultDirection(accountType(type))
}

async function addRow(): Promise<void> {
  rows.value.push(newRow('bank', '', props.mainCurrency))
  await nextTick()
  const names = list.value?.querySelectorAll<HTMLInputElement>('[data-name] input')
  names?.[names.length - 1]?.focus()
}

function removeRow(row: AccountRow): void {
  rows.value = rows.value.filter((r) => r.id !== row.id)
  rowErrors.value.delete(row.id)
}

/** Enter in the last row's balance adds a row (FEAT-BOOK-CREATE 2, step 3). */
function onBalanceKeydown(e: KeyboardEvent, row: AccountRow): void {
  if (e.key !== 'Enter' || row !== rows.value.at(-1)) return
  e.preventDefault()
  void addRow()
}

async function submit(): Promise<void> {
  if (pending.value) return
  error.value = null
  const errors = new Map<number, string>()
  for (const id of duplicateRows(rows.value)) errors.set(id, t('error.account.duplicate_name'))
  rowErrors.value = errors
  const named = rows.value.filter((r) => r.name.trim() !== '')
  if (errors.size > 0 || named.some((r) => !r.amountValid)) {
    await nextTick()
    list.value?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus()
    return
  }
  if (named.length === 0) {
    emit('done', false)
    return
  }
  const sent: SetUpAccountRowDto[] = named.map((r) => {
    const type = accountType(r.type)
    return {
      name: r.name.trim(),
      class: type.class,
      kind: type.kind,
      currency: r.currency,
      starting_balance: toStartingBalance(r.amount, r.direction),
    }
  })
  pending.value = true
  try {
    await client.call('set_up_accounts', {
      rows: sent,
      as_of: localToday(),
      labels: {
        account_name: t('setup.accounts.starting_balances'),
        description: t('setup.accounts.starting_balance'),
      },
    })
    emit('done', true)
  } catch (e) {
    const err = KuduCashError.from(e)
    const translate = (k: string, p?: Record<string, string>) => t(k, p ?? {})
    const te = (k: string) => i18n.te(k)
    const inner = err.details[0]
    const row = err.code === 'app.batch' ? named[parseCount(err.params.index, -1)] : undefined
    if (row && inner) {
      const message = presentError(
        new KuduCashError(inner.code, inner.params ?? {}),
        translate,
        te,
      ).message
      rowErrors.value = new Map([[row.id, message]])
    } else {
      error.value = presentError(err, translate, te).message
    }
  } finally {
    pending.value = false
  }
}

onMounted(async () => {
  await nextTick()
  list.value?.querySelector<HTMLInputElement>('[data-name] input')?.focus()
})
</script>

<template>
  <form class="accounts" novalidate @submit.prevent="submit">
    <p class="accounts__hint">{{ t('setup.accounts.hint') }}</p>
    <ul ref="list" class="accounts__rows">
      <li v-for="(row, i) in rows" :key="row.id" class="accounts__row">
        <div
          role="group"
          class="accounts__fields"
          :aria-label="t('setup.accounts.row', { n: String(i + 1) })"
        >
          <KField :label="t('setup.accounts.type')">
            <KSelect
              :model-value="row.type"
              :options="typeOptions"
              :label="t('setup.accounts.type')"
              @update:model-value="setType(row, $event)"
            />
          </KField>
          <KField :label="t('setup.accounts.name')" data-name v-bind="errorProps(row)">
            <KTextInput v-model="row.name" />
          </KField>
          <KField :label="t('setup.accounts.currency')">
            <KCombobox
              :model-value="row.currency"
              :options="currencyChoices"
              :label="t('setup.accounts.currency')"
              @update:model-value="row.currency = $event ?? row.currency"
            />
          </KField>
          <KField :label="t('setup.accounts.balance')">
            <div class="accounts__balance" @keydown="onBalanceKeydown($event, row)">
              <KAmountInput
                v-model="row.amount"
                :commodity="commodity(row.currency)"
                @update:valid="row.amountValid = $event"
              />
              <KSelect
                v-model="row.direction"
                :options="directionOptions(row)"
                :label="t('setup.accounts.direction')"
              />
            </div>
          </KField>
          <KIconButton
            class="accounts__remove"
            :label="
              row.name.trim()
                ? t('setup.accounts.remove_named', { name: row.name.trim() })
                : t('setup.accounts.remove')
            "
            :icon="Trash2"
            @click="removeRow(row)"
          />
        </div>
      </li>
    </ul>
    <div>
      <KButton @click="addRow">{{ t('setup.accounts.add') }}</KButton>
    </div>
    <div aria-live="polite">
      <KInlineMessage v-if="error" tone="danger">{{ error }}</KInlineMessage>
    </div>
    <slot name="actions" :pending="pending" />
  </form>
</template>

<style scoped>
.accounts,
.accounts__rows {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-4);
}
.accounts__rows {
  margin: 0;
  padding: 0;
  list-style: none;
}
.accounts__row {
  padding-block-end: var(--k-space-4);
  border-block-end: 1px solid var(--k-color-border-subtle);
}
.accounts__fields {
  display: flex;
  flex-wrap: wrap;
  gap: var(--k-space-3);
  align-items: end;
}
.accounts__balance {
  display: flex;
  gap: var(--k-space-2);
}
.accounts__hint {
  margin: 0;
  color: var(--k-color-text-muted);
}
</style>
