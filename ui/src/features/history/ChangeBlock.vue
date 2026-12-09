<script setup lang="ts">
import { computed, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ChangeViewDto, EntityStateDto } from '@/api/generated/types'
import OLink from '@/design-system/components/OLink.vue'
import { fullName } from '@/features/register/present'
import { useFormat } from '@/i18n/context'
import { formatDate } from '@/i18n/format/date'
import { diffChange, type DiffContext } from './diff'
import FieldChanges from './FieldChanges.vue'

/**
 * One changed entity of an entry (FEAT-HISTORY 4.2, 4.3): its name, a link to its own
 * history, its field changes, and the changes derived from it.
 */
const props = defineProps<{
  change: ChangeViewDto
  derived: readonly ChangeViewDto[]
  diffContext: DiffContext
  /** Field details start hidden in entries with more than 20 changes (4.4). */
  collapsed: boolean
}>()
const { t } = useI18n()
const ctx = useFormat()
const open = ref(!props.collapsed)
const detailsId = `change-${useId()}`

function nameOf(state: EntityStateDto | null): string {
  if (!state) return ''
  switch (state.entity) {
    case 'transaction':
      return state.state.description || t('history.block.no_description')
    case 'account': {
      const current = props.diffContext.accounts.get(state.state.id)
      return current ? fullName(current, props.diffContext.accounts) : state.state.name
    }
    case 'price':
      return t('history.block.price', {
        symbol: props.diffContext.commodities.get(state.state.commodity)?.symbol ?? '',
        date: formatDate(state.state.date, ctx.value, 'medium'),
      })
    case 'commodity':
      return state.state.symbol
    case 'book_meta':
      return t('history.block.book_meta')
    case 'book_settings':
      return t('history.block.book_settings')
  }
}

const name = computed(() => nameOf(props.change.after ?? props.change.before))
const link = computed(() => {
  const e = props.change.entity
  switch (e.kind) {
    case 'transaction':
      return `/history/transactions/${e.id}`
    case 'account':
      return `/history/accounts/${e.id}`
    case 'price':
      return `/history/prices/${e.id}`
    default:
      return null
  }
})
const diff = computed(() => diffChange(props.change, props.diffContext))
const derivedDiffs = computed(() => props.derived.map((d) => diffChange(d, props.diffContext)))
const kindText = computed(() =>
  diff.value.kind === 'created'
    ? t('history.diff.created')
    : diff.value.kind === 'deleted'
      ? t('history.diff.deleted')
      : null,
)
</script>

<template>
  <article class="change-block">
    <header class="change-block__head">
      <h2 class="change-block__name">{{ name }}</h2>
      <span v-if="kindText" class="change-block__kind">{{ kindText }}</span>
      <OLink v-if="link" :to="link">{{ t('history.block.show_history') }}</OLink>
      <button
        v-if="collapsed"
        type="button"
        class="change-block__toggle"
        :aria-expanded="open ? 'true' : 'false'"
        :aria-controls="detailsId"
        @click="open = !open"
      >
        {{ open ? t('history.block.hide_details') : t('history.block.show_details') }}
      </button>
    </header>
    <div v-if="open" :id="detailsId">
      <FieldChanges :diff="diff" />
      <section
        v-for="(d, i) in derivedDiffs"
        :key="i"
        class="change-block__derived"
        :aria-label="t('history.block.derived')"
      >
        <h3 class="change-block__derived-head">{{ t('history.block.derived') }}</h3>
        <FieldChanges :diff="d" />
      </section>
    </div>
  </article>
</template>

<style scoped>
.change-block {
  padding-block: var(--o-space-3);
  border-block-end: 1px solid var(--o-color-border);
}
.change-block__head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: var(--o-space-3);
  margin-block-end: var(--o-space-2);
}
.change-block__name {
  margin: 0;
  font-size: var(--o-text-md);
  line-height: var(--o-text-md-lh);
  font-weight: var(--o-weight-semibold);
}
.change-block__kind {
  color: var(--o-color-text-muted);
}
.change-block__toggle {
  border: 0;
  background: none;
  padding: 0;
  color: var(--o-color-accent);
  cursor: pointer;
  font: inherit;
}
.change-block__toggle:focus-visible {
  outline: var(--o-focus-ring);
  outline-offset: var(--o-focus-ring-offset);
}
.change-block__derived {
  margin-block-start: var(--o-space-3);
  padding-inline-start: var(--o-space-4);
  border-inline-start: 1px solid var(--o-color-border);
}
.change-block__derived-head {
  margin: 0 0 var(--o-space-1);
  font-size: var(--o-text-sm);
  line-height: var(--o-text-sm-lh);
  font-weight: var(--o-weight-semibold);
}
</style>
