<script setup lang="ts">
import { X } from '@lucide/vue'
import Decimal from 'decimal.js'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AccountDto, CommodityDto, DecimalText, ReconcileDto } from '@/api/generated/types'
import OAmountInput from '@/design-system/components/OAmountInput.vue'
import OCombobox from '@/design-system/components/OCombobox.vue'
import OField from '@/design-system/components/OField.vue'
import OIconButton from '@/design-system/components/OIconButton.vue'
import OSelect from '@/design-system/components/OSelect.vue'
import OTextInput from '@/design-system/components/OTextInput.vue'
import type { ComboOption } from '@/design-system/components/menu'
import { useFormat } from '@/i18n/context'
import { commodityView, type CommodityView } from '@/i18n/format/commodity'
import { formatMoney } from '@/i18n/format/money'
import type { UiLanguage } from '@/i18n/locale'
import type { MessageKey } from '@/i18n/msg'
import { buildTree } from '@/shell/tree'
import { place, type EntryGrid, type EntryLayout } from './entry-layout'
import {
  emptyExpertLine,
  imbalance,
  type ExpertLine,
  type ExpertState,
  type Side,
} from './entry-form'

/**
 * The expert split editor (FEAT-REGISTER 7.3; M7b plan decision 10): every split,
 * including this account's own, with Debit and Credit unsigned. The imbalance footer is a
 * preview; the core's `transaction.unbalanced` decides.
 */
const props = defineProps<{
  state: ExpertState
  accounts: readonly AccountDto[]
  language: UiLanguage
  commodityOf: (account: string) => CommodityDto | undefined
  currencies: readonly CommodityDto[]
  /** Lines in the register's columns, or wrapping with labels (§5.10, §7.3). */
  layout: EntryLayout
  grid: EntryGrid
}>()
const emit = defineEmits<{ edit: [apply: (state: ExpertState) => ExpertState] }>()
const { t } = useI18n()
const ctx = useFormat()

const columns = computed(() => props.layout === 'columns')
const at = (column: string | null, row: number) => place(props.layout, column, row)
/** An amount in another commodity goes below Debit and Credit (§7.3). */
const sides = computed(() => props.grid.sides ?? props.grid.amount)
/** The remove button: after Credit, or below it when Credit is the last column. */
const removePlace = computed(() =>
  props.grid.afterCredit !== null ? at(props.grid.afterCredit, 1) : at(props.grid.credit, 2),
)

/** An empty line always waits at the end, as in the plain editor (§7.2). */
function withSpareLine(next: ExpertState): ExpertState {
  const lines = [...next.lines]
  const empty = (l: ExpertLine) => l.account === null && l.value === null
  while (lines.length > 1 && empty(lines.at(-1) as ExpertLine) && empty(lines.at(-2) as ExpertLine))
    lines.pop()
  if (lines.length === 0 || !empty(lines.at(-1) as ExpertLine)) lines.push(emptyExpertLine())
  return { ...next, lines }
}
/** As in EntryFields: edits are functions of the state the parent holds at that moment. */
function edit(apply: (s: ExpertState) => ExpertState) {
  emit('edit', (s) => withSpareLine(apply(s)))
}
// The first render already has its spare line.
if (props.state.lines.length === 0 || props.state.lines.at(-1)?.account !== null) edit((s) => s)

function updateLine(key: string, patch: Partial<ExpertLine>) {
  edit((s) => ({ ...s, lines: s.lines.map((l) => (l.key === key ? { ...l, ...patch } : l)) }))
}
function setSide(key: string, side: Side, v: DecimalText | null) {
  edit((s) => {
    const line = s.lines.find((l) => l.key === key)
    // Typing into the other side moves the split there; clearing its own side empties it.
    if (line === undefined || (v === null && line.side !== side)) return s
    return { ...s, lines: s.lines.map((l) => (l.key === key ? { ...l, side, value: v } : l)) }
  })
}
function remove(key: string) {
  edit((s) => ({ ...s, lines: s.lines.filter((l) => l.key !== key) }))
}

const options = computed<ComboOption<string>[]>(() => {
  const tree = buildTree(props.accounts, {
    expert: true,
    showHidden: true,
    language: props.language,
  })
  const out: ComboOption<string>[] = []
  const walk = (id: string, group: string) => {
    const n = tree.byId.get(id)
    if (!n) return
    if (!n.placeholder)
      out.push({ value: n.id, label: n.path === '' ? n.name : `${n.path} › ${n.name}`, group })
    for (const c of n.childIds) walk(c, group)
  }
  for (const g of tree.groups) {
    const label = t(`shell.tree.group.${g.group}.expert` as MessageKey)
    for (const r of g.roots) walk(r.id, label)
  }
  return out
})
const currencyOptions = computed(() =>
  props.currencies.filter((c) => c.is_currency).map((c) => ({ value: c.id, label: c.symbol })),
)
const UNKNOWN: CommodityView = { kind: 'currency', code: 'XXX', scale: 2 }
const money = computed<CommodityView>(() => {
  const c = props.currencies.find((x) => x.id === props.state.currency)
  return c === undefined ? UNKNOWN : commodityView(c)
})
const otherCommodity = (l: ExpertLine) => {
  if (l.account === null) return undefined
  const c = props.commodityOf(l.account)
  return c !== undefined && c.id !== props.state.currency ? c : undefined
}
const R: Record<ReconcileDto['kind'], MessageKey> = {
  not_reconciled: 'register.split.r_state.n.expert',
  cleared: 'register.split.r_state.c.expert',
  reconciled: 'register.split.r_state.y.expert',
}
const off = computed(() => imbalance(props.state))
const balanced = computed(() => new Decimal(off.value).isZero())
</script>

<template>
  <div class="expert-splits" :class="`expert-splits--${layout}`">
    <OField
      v-if="!columns"
      :label="t('register.split.currency.expert')"
      class="expert-splits__currency"
    >
      <OSelect
        :model-value="state.currency"
        :label="t('register.split.currency.expert')"
        :options="currencyOptions"
        @update:model-value="(c) => edit((s) => ({ ...s, currency: c }))"
      />
    </OField>
    <div
      v-for="(l, i) in state.lines"
      :key="l.key"
      class="expert-splits__line"
      role="group"
      :aria-label="t('register.split.line', { n: String(i + 1) })"
      :data-line="l.key"
    >
      <OField
        :label="t('register.split.action.expert')"
        :hide-label="columns"
        class="expert-splits__cell"
        data-part="action"
        :style="at(grid.action, 1)"
      >
        <OTextInput
          :model-value="l.action"
          @update:model-value="(a) => updateLine(l.key, { action: a })"
        />
      </OField>
      <OField
        :label="t('register.split.memo.expert')"
        :hide-label="columns"
        class="expert-splits__cell"
        data-part="memo"
        :style="at(grid.description, 1)"
      >
        <OTextInput
          :model-value="l.memo"
          v-bind="columns ? { placeholder: t('register.split.memo.expert') } : {}"
          @update:model-value="(m) => updateLine(l.key, { memo: m })"
        />
      </OField>
      <div class="expert-splits__cell" data-part="category" :style="at(grid.category, 1)">
        <OCombobox
          :model-value="l.account"
          :label="t('register.column.account')"
          :options="options"
          @update:model-value="(a) => updateLine(l.key, { account: a })"
        />
      </div>
      <span
        class="expert-splits__cell expert-splits__r"
        :style="at(grid.reconcile, 1)"
        :title="t('register.column.r.expert')"
        >{{ t(R[l.reconcile.kind]) }}</span
      >
      <div class="expert-splits__cell" data-part="debit" :style="at(grid.debit, 1)">
        <OAmountInput
          :model-value="l.side === 'debit' ? l.value : null"
          :commodity="money"
          :label="t('register.entry.debit.expert')"
          @update:model-value="(v) => setSide(l.key, 'debit', v)"
        />
      </div>
      <div class="expert-splits__cell" data-part="credit" :style="at(grid.credit, 1)">
        <OAmountInput
          :model-value="l.side === 'credit' ? l.value : null"
          :commodity="money"
          :label="t('register.entry.credit.expert')"
          @update:model-value="(v) => setSide(l.key, 'credit', v)"
        />
      </div>
      <div
        v-if="otherCommodity(l)"
        class="expert-splits__cell"
        data-part="amount"
        :style="at(sides, 2)"
      >
        <OAmountInput
          :model-value="l.amount"
          :commodity="commodityView(otherCommodity(l) as CommodityDto)"
          :label="
            t('register.split.amount.expert', { code: (otherCommodity(l) as CommodityDto).symbol })
          "
          @update:model-value="(v) => updateLine(l.key, { amount: v })"
        />
      </div>
      <div class="expert-splits__cell" :style="removePlace">
        <OIconButton
          v-if="i < state.lines.length - 1"
          :label="t('register.split.remove')"
          :icon="X"
          @click="remove(l.key)"
        />
      </div>
    </div>
    <div class="expert-splits__line">
      <OField
        v-if="columns"
        :label="t('register.split.currency.expert')"
        class="expert-splits__cell expert-splits__currency"
        :style="at(grid.description, 1)"
      >
        <OSelect
          :model-value="state.currency"
          :label="t('register.split.currency.expert')"
          :options="currencyOptions"
          @update:model-value="(c) => edit((s) => ({ ...s, currency: c }))"
        />
      </OField>
      <p
        class="expert-splits__cell expert-splits__footer"
        :class="{ 'expert-splits__footer--warning': !balanced }"
        :style="at(`${grid.category} / ${grid.afterCredit ?? '-1'}`, 1)"
        role="status"
      >
        {{
          balanced
            ? t('register.split.balanced.expert')
            : t('register.split.imbalance.expert', {
                amount: formatMoney(off, money, ctx, { sign: 'always' }),
              })
        }}
      </p>
    </div>
  </div>
</template>

<style scoped>
.expert-splits {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-2);
  inline-size: 100%;
}
.expert-splits--stacked {
  gap: var(--o-space-3);
}
.expert-splits--stacked .expert-splits__line {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: var(--o-space-3);
}
/* Each split is a row of the register's columns (FEAT-REGISTER 7.3). */
.expert-splits--columns .expert-splits__line {
  display: grid;
  grid-template-columns: var(--o-table-columns);
  align-items: start;
  row-gap: var(--o-space-2);
}
.expert-splits--columns .expert-splits__cell {
  min-inline-size: 0;
  padding-inline: var(--o-cell-padding-x);
}
.expert-splits__r {
  min-inline-size: var(--o-space-5);
  padding-block: var(--o-space-2);
  text-align: center;
}
.expert-splits__footer {
  margin: 0;
  padding-block: var(--o-space-2);
  font-size: var(--o-text-sm);
  color: var(--o-color-text-muted);
}
.expert-splits--columns .expert-splits__footer {
  text-align: end;
}
.expert-splits__footer--warning {
  color: var(--o-color-warning);
}
</style>
