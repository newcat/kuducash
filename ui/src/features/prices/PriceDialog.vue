<script setup lang="ts">
import { useQueryClient } from '@tanstack/vue-query'
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { CreatedSecurityDto, DateText, DecimalText, PriceDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import { localToday, queryKeys, useAllCommodities, useBookOverview } from '@/api/queries'
import type { ComboOption } from '@/design-system/components/menu'
import KButton from '@/design-system/components/KButton.vue'
import KCombobox from '@/design-system/components/KCombobox.vue'
import KDateInput from '@/design-system/components/KDateInput.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KField from '@/design-system/components/KField.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KSkeleton from '@/design-system/components/KSkeleton.vue'
import KAmountInput from '@/design-system/components/KAmountInput.vue'
import SecurityDialog from '@/features/securities/SecurityDialog.vue'
import { useFormat } from '@/i18n/context'
import { commodityView, type CommodityView } from '@/i18n/format/commodity'
import { formatPrice } from '@/i18n/format/money'
import { debounce } from '@/lib/debounce'
import { useConnectionStore } from '@/stores/connection'
import { usePrefsStore } from '@/stores/prefs'
import type { PriceDialogRequest } from './dialog'
import { commodityTitle, priceErrors } from './present'
import { pricesKeys } from './queries'

/**
 * Add a price / Edit price (FEAT-PRICES 5): the replace warning comes from the core, and the
 * core's validation is authoritative; the checks here only save a round trip (P8).
 */
const props = defineProps<{ request: PriceDialogRequest }>()
const emit = defineEmits<{ close: [] }>()
const i18n = useI18n()
const { t } = i18n
const client = useClient()
const ctx = useFormat()
const prefs = usePrefsStore()
const connection = useConnectionStore()
const queryClient = useQueryClient()
const commodities = useAllCommodities()
const overview = useBookOverview()

const edit = computed(() => (props.request.mode === 'edit' ? props.request.row : null))
const initial = props.request
const open = ref(true)
const commodity = ref<string | null>(
  initial.mode === 'edit' ? initial.row.price.commodity : initial.commodity,
)
const currency = ref<string | null>(initial.mode === 'edit' ? initial.row.price.currency : null)
const date = ref<DateText | null>(
  initial.mode === 'edit' ? initial.row.price.date : (initial.date ?? localToday()),
)
const value = ref<DecimalText | null>(initial.mode === 'edit' ? initial.row.price.value : null)
/** False while the Price field holds text that isn't a price. */
const valid = ref(true)
const priceInput = ref<{ validate: () => boolean } | null>(null)
/** Fixed when opened from a price list or an existing price (5.1). */
const fixed = initial.mode === 'edit' || initial.commodity !== null

const expert = computed(() => prefs.prefs.expert)
const all = computed(() => commodities.data.value ?? [])
const byId = computed(() => new Map(all.value.map((c) => [c.id, c])))
const commodityOptions = computed<ComboOption<string>[]>(() =>
  all.value.map((c) => ({ value: c.id, label: commodityTitle(c, expert.value) })),
)
const currencyOptions = computed<ComboOption<string>[]>(() =>
  all.value
    .filter((c) => c.is_currency)
    .map((c) => ({ value: c.id, label: `${c.symbol} · ${c.name}` })),
)

// The default of "Price in" (3.5): the row currency of the commodity, else the book's.
let currencyTouched = initial.mode === 'edit'
async function defaultCurrency(id: string): Promise<void> {
  let chosen: string | null = null
  try {
    chosen = (await client.call('price_update_row', { commodity: id, date: localToday() })).currency
  } catch {
    chosen = overview.data.value?.settings.default_currency ?? null
  }
  if (!currencyTouched && commodity.value === id) currency.value = chosen
}
watch(
  commodity,
  (id) => {
    if (id !== null && initial.mode === 'add') void defaultCurrency(id)
  },
  { immediate: true },
)
watch(
  () => overview.data.value,
  (o) => {
    if (currency.value === null && !currencyTouched && commodity.value === null)
      currency.value = o?.settings.default_currency ?? null
  },
  { immediate: true },
)

/** The typed price, while it is one. */
const priceValue = computed<DecimalText | null>(() => (valid.value ? value.value : null))
const future = computed(() => date.value !== null && date.value > localToday())

// The replace warning (5.2, 6.4), asked of the core whenever the four fields are valid.
const existing = ref<PriceDto | null>(null)
async function runCheck(): Promise<void> {
  if (
    commodity.value === null ||
    currency.value === null ||
    commodity.value === currency.value ||
    date.value === null ||
    future.value ||
    priceValue.value === null
  ) {
    existing.value = null
    return
  }
  try {
    existing.value = await client.call(
      'user_price_on',
      {
        commodity: commodity.value,
        currency: currency.value,
        date: date.value,
        except: edit.value?.price.id ?? null,
      },
      { background: true },
    )
  } catch {
    existing.value = null
  }
}
const check = debounce(() => {
  void runCheck()
}, 250)
watch(
  [commodity, currency, date, priceValue],
  () => {
    check()
  },
  { immediate: true },
)
onBeforeUnmount(() => {
  check.cancel()
})
const replaceText = computed(() => {
  const e = existing.value
  const cur = currency.value === null ? undefined : byId.value.get(currency.value)
  return e && cur
    ? t('prices.dialog.replace', { price: formatPrice(e.value, commodityView(cur), ctx.value) })
    : null
})

// "Add security…" below the field (FEAT-COMMODITIES 5.1); what is typed here stays.
const addingSecurity = ref(false)
function securityCreated(r: CreatedSecurityDto): void {
  addingSecurity.value = false
  commodity.value = r.security.id
}

const errors = ref<{
  commodity?: string
  currency?: string
  date?: string
  price?: string
  general?: string
}>({})
const saving = ref(false)

function validate(): boolean {
  const keys = priceErrors(
    {
      commodity: commodity.value,
      currency: currency.value,
      date: date.value,
      price: priceValue.value,
    },
    localToday(),
  )
  // Invalid text shows the field's own error; only an empty field needs the price message.
  const typed = priceInput.value?.validate() ?? true
  if (!typed) delete keys.price
  errors.value = Object.fromEntries(Object.entries(keys).map(([field, key]) => [field, t(key)]))
  return typed && Object.keys(keys).length === 0
}

const FIELD_OF: Record<string, 'currency' | 'date' | 'price'> = {
  'price.same_commodity': 'currency',
  'price.currency_not_a_currency': 'currency',
  'price.future_date': 'date',
  'price.date_out_of_range': 'date',
  'price.too_many_digits': 'price',
  'price.not_positive': 'price',
  'price.overflow': 'price',
  'price.invalid': 'price',
}

async function save(): Promise<void> {
  if (saving.value || !validate()) return
  const p = priceValue.value
  if (p === null || commodity.value === null || currency.value === null || date.value === null)
    return
  saving.value = true
  try {
    if (connection.readOnly) throw new KuduCashError(connection.blockedCode)
    const notAfter = localToday()
    const row = edit.value
    if (row)
      await client.call('edit_price', {
        id: row.price.id,
        currency: currency.value,
        date: date.value,
        value: p,
        not_after: notAfter,
      })
    else
      await client.call('set_price', {
        draft: {
          commodity: commodity.value,
          currency: currency.value,
          date: date.value,
          value: p,
          source: 'user',
        },
        not_after: notAfter,
      })
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: pricesKeys.all }),
      queryClient.invalidateQueries({ queryKey: ['sidebar'] }),
      queryClient.invalidateQueries({ queryKey: ['overview'] }),
      queryClient.invalidateQueries({ queryKey: queryKeys.peekUndo }),
    ])
    open.value = false
    emit('close')
  } catch (e) {
    const err = KuduCashError.from(e)
    const message = presentError(
      err,
      (k, p2) => t(k, p2 ?? {}),
      (k) => i18n.te(k),
    ).message
    const field = FIELD_OF[err.code]
    errors.value = field ? { [field]: message } : { general: message }
  } finally {
    saving.value = false
  }
}

function onOpen(value: boolean): void {
  open.value = value
  if (!value) emit('close')
}
const title = computed(() =>
  edit.value ? t('prices.dialog.title_edit') : t('prices.dialog.title_add'),
)
const commodityLabel = computed(() =>
  expert.value ? t('prices.dialog.commodity.expert') : t('prices.dialog.commodity.plain'),
)
const symbol = computed(() =>
  commodity.value ? (byId.value.get(commodity.value)?.symbol ?? '') : '',
)
/**
 * The currency the price is stated in, the Price field's affix ("1 VWCE = [98.41] EUR");
 * null until it is known (the commodities, or the row's currency, are still loading).
 */
const currencyView = computed<CommodityView | null>(() => {
  const c = currency.value === null ? undefined : byId.value.get(currency.value)
  return c ? commodityView(c) : null
})
</script>

<template>
  <KDialog :open="open" :title="title" @update:open="onOpen">
    <KSkeleton v-if="commodities.isPending.value" :rows="4" />
    <form v-else class="price-dialog" novalidate @submit.prevent="save">
      <KInlineMessage v-if="edit?.price.source === 'import'" tone="info">
        {{ t('prices.dialog.import_note') }}
      </KInlineMessage>
      <KField :label="commodityLabel" :error="errors.commodity ?? ''">
        <KCombobox
          v-model="commodity"
          :options="commodityOptions"
          :label="commodityLabel"
          :disabled="fixed"
        />
        <div v-if="!fixed">
          <KButton :disabled="connection.readOnly" @click="addingSecurity = true">{{
            t('command.security.add')
          }}</KButton>
        </div>
      </KField>
      <KField :label="t('prices.dialog.price_in')" :error="errors.currency ?? ''">
        <KCombobox
          :model-value="currency"
          :options="currencyOptions"
          :label="t('prices.dialog.price_in')"
          @update:model-value="
            (v) => {
              currencyTouched = true
              currency = v
            }
          "
        />
      </KField>
      <KField :label="t('prices.dialog.date')" :error="errors.date ?? ''">
        <KDateInput v-model="date" :label="t('prices.dialog.date')" />
      </KField>
      <KField :label="t('prices.dialog.price')" :error="errors.price ?? ''">
        <div class="price-dialog__price">
          <span v-if="symbol">{{ t('prices.dialog.equals', { symbol }) }}</span>
          <KAmountInput
            v-if="currencyView"
            ref="priceInput"
            v-model="value"
            :commodity="currencyView"
            price
            @update:valid="(v) => (valid = v)"
          />
          <KSkeleton v-else :rows="1" />
        </div>
      </KField>
      <KInlineMessage v-if="replaceText" tone="warning">{{ replaceText }}</KInlineMessage>
      <KInlineMessage v-if="errors.general" tone="danger">{{ errors.general }}</KInlineMessage>
      <footer class="price-dialog__footer">
        <KButton @click="onOpen(false)">{{ t('prices.dialog.cancel') }}</KButton>
        <KButton variant="primary" type="submit" :pending="saving">{{
          t('prices.dialog.save')
        }}</KButton>
      </footer>
    </form>
  </KDialog>
  <SecurityDialog
    v-if="addingSecurity"
    with-account
    @close="addingSecurity = false"
    @created="securityCreated"
  />
</template>

<style scoped>
.price-dialog {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-5);
}
.price-dialog__price {
  display: flex;
  align-items: center;
  gap: var(--k-space-3);
}
.price-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
}
</style>
