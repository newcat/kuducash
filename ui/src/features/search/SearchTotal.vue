<script setup lang="ts">
import { TriangleAlert } from '@lucide/vue'
import { computed, h } from 'vue'
import { useI18n } from 'vue-i18n'
import { RouterLink } from 'vue-router'
import type { AccountDto, AggregateValuationDto, SearchTotalDto } from '@/api/generated/types'
import OAmount from '@/design-system/components/OAmount.vue'
import OIcon from '@/design-system/components/OIcon.vue'
import OSkeleton from '@/design-system/components/OSkeleton.vue'
import OTooltip from '@/design-system/components/OTooltip.vue'
import { useFormat } from '@/i18n/context'
import type { CommodityView } from '@/i18n/format/commodity'
import { formatDate } from '@/i18n/format/date'
import { formatMoney } from '@/i18n/format/money'
import { totalDirection, totalMarker } from './present'

/**
 * The summary strip's total (FEAT-SEARCH 5). Every figure is the core's; this only shows it, with
 * the warning icon of an incomplete or stale aggregate (5.5).
 */
const props = defineProps<{
  total: SearchTotalDto | undefined
  /** The account or category filter, for the direction word after its total. */
  account: AccountDto | undefined
  commodity: (id: string) => CommodityView
  /** The total is being recalculated (UX-PRINCIPLES P6). */
  pending: boolean
}>()
const { t } = useI18n()
const ctx = useFormat()

const direction = computed(() => {
  if (props.total?.kind !== 'account') return null
  const key = totalDirection(props.account, props.total.total.known.amount.startsWith('-'))
  return key === null ? null : t(key).toLocaleLowerCase(ctx.value.language)
})

function markerText(v: AggregateValuationDto): string | null {
  const marker = totalMarker(v)
  if (marker === 'incomplete') {
    const list = v.unconverted
      .map((m) => formatMoney(m.amount, props.commodity(m.commodity), ctx.value))
      .join(', ')
    return t('search.total.incomplete', { list })
  }
  if (marker === 'stale') {
    const oldest = v.prices_used.map((p) => p.date).sort()[0]
    return t('shell.tree.stale', { date: oldest ? formatDate(oldest, ctx.value, 'medium') : '' })
  }
  return null
}

/** One amount of the strip with its warning icon; a missing price links to Update prices. */
const Part = (p: { value: AggregateValuationDto; magnitude?: boolean }) => {
  const text = markerText(p.value)
  const focus = p.value.unconverted[0]?.commodity
  const icon = h(OIcon, { icon: TriangleAlert, size: 'sm', label: text ?? '' })
  return h('span', { class: 'search-total__part' }, [
    h(OAmount, {
      value: p.value.known.amount,
      commodity: props.commodity(p.value.known.commodity),
      // The direction word carries the sign, so the amount shows its magnitude ('expert' is unsigned).
      role: p.magnitude === true ? 'expert' : 'headline',
    }),
    text === null
      ? null
      : h(OTooltip, { text }, () =>
          focus === undefined
            ? h('span', { class: 'search-total__marker', tabindex: -1 }, [icon])
            : h(RouterLink, { class: 'search-total__marker', to: `/prices?focus=${focus}` }, () => [
                icon,
              ]),
        ),
  ])
}
</script>

<template>
  <p class="search-total">
    <OSkeleton v-if="total === undefined" :rows="1" class="search-total__skeleton" />
    <i18n-t
      v-else-if="total.kind === 'flows'"
      keypath="search.total.flows"
      tag="span"
      scope="global"
    >
      <template #spent><Part :value="total.spent" /></template>
      <template #received><Part :value="total.received" /></template>
    </i18n-t>
    <i18n-t
      v-else
      :keypath="direction === null ? 'search.total.account' : 'search.total.account_direction'"
      tag="span"
      scope="global"
    >
      <template #amount><Part :value="total.total" :magnitude="direction !== null" /></template>
      <template v-if="direction !== null" #direction>{{ direction }}</template>
    </i18n-t>
    <span v-if="pending && total !== undefined" class="search-total__pending" aria-hidden="true">
      …
    </span>
  </p>
</template>

<style scoped>
.search-total {
  margin: 0;
  display: inline-flex;
  align-items: center;
  gap: var(--o-space-2);
  font-weight: var(--o-weight-semibold);
}
.search-total__skeleton {
  min-inline-size: calc(var(--o-space-9) * 3);
}
.search-total__pending {
  color: var(--o-color-text-muted);
}
:deep(.search-total__part) {
  display: inline-flex;
  align-items: center;
  gap: var(--o-space-1);
}
:deep(.search-total__marker) {
  display: inline-flex;
  color: var(--o-color-warning);
}
</style>
