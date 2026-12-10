<script setup lang="ts">
import { ChevronRight, TriangleAlert } from '@lucide/vue'
import { computed, nextTick, onMounted, ref, useId, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { MoneyDto } from '@/api/generated/types'
import OAmount from '@/design-system/components/OAmount.vue'
import OBadge from '@/design-system/components/OBadge.vue'
import OIcon from '@/design-system/components/OIcon.vue'
import OTooltip from '@/design-system/components/OTooltip.vue'
import type { NamedIcon } from '@/features/accounts/account-types'
import { useFormat } from '@/i18n/context'
import type { CommodityView } from '@/i18n/format/commodity'
import { formatDate } from '@/i18n/format/date'
import { formatMoney } from '@/i18n/format/money'
import type { RowValue } from './sidebar-values'

/** The content of one tree row: icon, name, badges, amount and its marker (FEAT-ACCOUNTS 3.2). */
const props = defineProps<{
  label: string
  hasChildren: boolean
  expanded: boolean
  icon: NamedIcon | null
  hidden: boolean
  draft: boolean
  value: RowValue | null
  commodities: ReadonlyMap<string, CommodityView>
  /** The name is an inline field (FEAT-ACCOUNTS 2.5). */
  renaming?: boolean
  renameError?: string | null
}>()
const emit = defineEmits<{
  chevron: []
  rename: [name: string]
  cancelRename: []
  leaveRename: []
}>()
const { t } = useI18n()
const ctx = useFormat()

// Inline rename: Enter saves, Esc or leaving the field cancels; the tree's own keys pause
// meanwhile.
const draftName = ref(props.label)
const input = useTemplateRef<HTMLInputElement>('input')
const errorId = `rename-${useId()}`
async function focusInput(): Promise<void> {
  await nextTick()
  input.value?.focus()
  input.value?.select()
}
watch(
  () => props.renaming,
  (on) => {
    if (on) {
      draftName.value = props.label
      void focusInput()
    }
  },
)
onMounted(() => {
  if (props.renaming) void focusInput()
})
function onRenameKey(e: KeyboardEvent): void {
  e.stopPropagation()
  if (e.isComposing) return
  if (e.key === 'Enter') {
    e.preventDefault()
    emit('rename', draftName.value)
  } else if (e.key === 'Escape') {
    e.preventDefault()
    emit('cancelRename')
  }
}

const view = (m: MoneyDto | null) => (m ? (props.commodities.get(m.commodity) ?? null) : null)
const money = (m: MoneyDto) => {
  const c = view(m)
  return c ? formatMoney(m.amount, c, ctx.value) : ''
}
const date = (d: string | null) => (d ? formatDate(d, ctx.value, 'medium') : '')

const amount = computed(() => {
  const m = props.value?.amount ?? null
  const c = view(m)
  return m && c ? { value: m.amount, commodity: c } : null
})

/** The tooltip of a holding: "5.0000 VWCE × €200.00, Nov 28, 2026". */
const holdingText = computed(() => {
  const h = props.value?.holding
  if (!h?.unitPrice) return ''
  return t('shell.tree.holding', {
    quantity: money(h.quantity),
    price: money(h.unitPrice),
    date: date(h.date),
  })
})

/** A missing or old price links to its place in Update prices (FEAT-PRICES 1.2, 3.7). */
const priceLink = computed(() => {
  const v = props.value
  const commodity = v?.holding?.quantity.commodity
  return (v?.marker === 'missing' || v?.marker === 'stale') && commodity
    ? `/prices?focus=${commodity}`
    : null
})

/** The marker's sentence, which is also its accessible name. */
const markerText = computed(() => {
  const v = props.value
  switch (v?.marker) {
    case 'stale':
      return t('shell.tree.stale', { date: date(v.holding?.date ?? null) })
    case 'missing': {
      const q = v.holding ? view(v.holding.quantity) : null
      return t('shell.tree.no_price', { symbol: q?.kind === 'security' ? q.symbol : '' })
    }
    case 'incomplete':
      return t('shell.tree.incomplete', { list: v.unconverted.map(money).join(', ') })
    default:
      return ''
  }
})
</script>

<template>
  <span
    v-if="hasChildren"
    class="account-tree__chevron"
    :class="{ 'account-tree__chevron--open': expanded }"
    @click.stop="emit('chevron')"
  >
    <OIcon :icon="ChevronRight" size="sm" />
  </span>
  <span v-else class="account-tree__chevron" />
  <OIcon
    v-if="icon"
    class="account-tree__icon"
    :icon="icon.icon"
    size="sm"
    :data-icon="icon.name"
  />
  <span v-if="renaming" class="account-tree__rename">
    <input
      ref="input"
      v-model="draftName"
      class="account-tree__rename-input"
      :aria-label="t('accounts.dialog.name')"
      :aria-invalid="renameError ? 'true' : undefined"
      :aria-describedby="renameError ? errorId : undefined"
      @keydown="onRenameKey"
      @blur="emit('leaveRename')"
      @click.stop
    />
    <span v-if="renameError" :id="errorId" role="alert" class="account-tree__rename-error">
      {{ renameError }}
    </span>
  </span>
  <span v-else class="account-tree__name">{{ label }}</span>
  <OBadge v-if="hidden">{{ t('shell.tree.hidden') }}</OBadge>
  <OBadge v-if="draft">{{ t('drafts.badge') }}</OBadge>
  <OTooltip v-if="markerText" :text="markerText">
    <RouterLink
      v-if="priceLink"
      class="account-tree__marker"
      :to="priceLink"
      tabindex="-1"
      @click.stop
    >
      <OIcon :icon="TriangleAlert" size="sm" :label="markerText" />
    </RouterLink>
    <span v-else class="account-tree__marker" tabindex="-1">
      <OIcon :icon="TriangleAlert" size="sm" :label="markerText" />
    </span>
  </OTooltip>
  <template v-if="amount">
    <OTooltip v-if="holdingText" :text="holdingText">
      <span class="account-tree__amount">
        <OAmount :value="amount.value" :commodity="amount.commodity" role="balance" />
      </span>
    </OTooltip>
    <OAmount
      v-else
      class="account-tree__amount"
      :value="amount.value"
      :commodity="amount.commodity"
      role="balance"
    />
    <span v-if="holdingText" class="o-visually-hidden">{{ holdingText }}</span>
  </template>
  <span v-else-if="value" class="account-tree__amount" aria-hidden="true">—</span>
</template>

<style scoped>
.account-tree__chevron {
  display: inline-flex;
  flex: none;
  inline-size: var(--o-icon-sm);
  transition: transform var(--o-duration-fast) var(--o-ease-standard);
}
.account-tree__chevron--open {
  transform: rotate(90deg);
}
.account-tree__icon {
  color: var(--o-color-text-muted);
}
.account-tree__name {
  flex: 1;
  min-inline-size: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.account-tree__rename {
  position: relative;
  flex: 1;
  min-inline-size: 0;
}
.account-tree__rename-input {
  box-sizing: border-box;
  inline-size: 100%;
  padding-inline: var(--o-space-1);
  border: 1px solid var(--o-color-border-strong);
  border-radius: var(--o-radius-sm);
  background: var(--o-color-surface);
  color: var(--o-color-text);
  font: inherit;
}
.account-tree__rename-input[aria-invalid='true'] {
  border-color: var(--o-color-danger);
}
.account-tree__rename-error {
  position: absolute;
  inset-block-start: 100%;
  inset-inline-start: 0;
  z-index: 1;
  padding: var(--o-space-1) var(--o-space-2);
  border-radius: var(--o-radius-sm);
  background: var(--o-color-surface-raised);
  box-shadow: var(--o-shadow-popover);
  color: var(--o-color-danger);
  font-size: var(--o-text-sm);
  white-space: normal;
}
.account-tree__marker {
  display: inline-flex;
  color: var(--o-color-warning);
}
.account-tree__amount {
  flex: none;
}
@media (prefers-reduced-motion: reduce) {
  .account-tree__chevron {
    transition: none;
  }
}
</style>
