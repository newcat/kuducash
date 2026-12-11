<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { FilterCountsDto, LineFilterDto } from '@/api/generated/types'
import OField from '@/design-system/components/OField.vue'
import OTextInput from '@/design-system/components/OTextInput.vue'
import { useFormat } from '@/i18n/context'
import { formatDecimal } from '@/i18n/format/number'
import { debounce } from '@/lib/debounce'
import { FILTERS } from './present'

/**
 * The review's filters (FEAT-IMPORT-BANK 5.5): All, Needs a category, Suggested, Matches, Already
 * imported, Skipped and Problems, each with its count, and a text filter on description
 * and payment text. The counts stay visible without scrolling.
 */
const props = defineProps<{ counts: FilterCountsDto | null }>()
const filter = defineModel<LineFilterDto>('filter', { required: true })
/** The text that reaches the query, a pause after typing (NFR-PERFORMANCE 3.4). */
const text = defineModel<string>('text', { required: true })
const { t } = useI18n()
const format = useFormat()

const typed = ref(text.value)
const send = debounce((value: string) => {
  text.value = value
}, 200)
watch(typed, (value) => {
  send(value)
})
onBeforeUnmount(() => {
  send.cancel()
})

const count = (f: LineFilterDto): string =>
  props.counts === null ? '' : formatDecimal(String(props.counts[f]), format.value.formats, 0)
</script>

<template>
  <div class="review-filters" role="search" :aria-label="t('import_bank.filter.label')">
    <div class="review-filters__chips" role="group" :aria-label="t('import_bank.filter.group')">
      <button
        v-for="f in FILTERS"
        :key="f"
        type="button"
        class="review-filters__chip"
        :aria-pressed="filter === f"
        @click="filter = f"
      >
        {{ t(`import_bank.filter.${f}`) }}
        <span class="review-filters__count">{{ count(f) }}</span>
      </button>
    </div>
    <OField :label="t('import_bank.filter.search')" class="review-filters__text">
      <OTextInput v-model="typed" type="search" />
    </OField>
  </div>
</template>

<style scoped>
.review-filters {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: var(--o-space-4);
}
.review-filters__chips {
  display: flex;
  flex-wrap: wrap;
  gap: var(--o-space-2);
}
.review-filters__chip {
  display: inline-flex;
  gap: var(--o-space-2);
  align-items: center;
  padding: var(--o-space-2) var(--o-space-4);
  border: 1px solid var(--o-color-border);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface);
  color: var(--o-color-text);
  font: inherit;
  cursor: pointer;
}
.review-filters__chip[aria-pressed='true'] {
  border-color: var(--o-color-accent);
  background: var(--o-color-surface-selected);
  font-weight: var(--o-weight-semibold);
}
.review-filters__chip:focus-visible {
  outline: var(--o-focus-ring);
  outline-offset: var(--o-focus-ring-offset);
}
.review-filters__count {
  color: var(--o-color-text-muted);
  font-variant-numeric: var(--o-font-numeric);
}
.review-filters__text {
  flex: 1;
  min-inline-size: calc(var(--o-space-9) * 3);
}
</style>
