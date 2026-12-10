<script setup lang="ts">
import { useQuery } from '@tanstack/vue-query'
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import type { CategoryLabelDto, LineRowDto, MatchChoiceDto } from '@/api/generated/types'
import OBadge from '@/design-system/components/OBadge.vue'
import OPopover from '@/design-system/components/OPopover.vue'
import type { CommodityView } from '@/i18n/format/commodity'
import MatchPopover from './MatchPopover.vue'

/**
 * The Match column's badge (FEAT-IMPORT-BANK 6.6): "{matching} of {available}". Hovering
 * it, or focusing it and pressing Space, opens the details and the choices; Esc closes it
 * and returns focus to the badge.
 */
const props = defineProps<{
  source: string
  row: LineRowDto
  commodity: CommodityView
  categoryName: (c: CategoryLabelDto) => string
}>()
const emit = defineEmits<{ choose: [choice: MatchChoiceDto, split: string | null] }>()
const { t } = useI18n()
const client = useClient()
const open = ref(false)

// Under the lines' key, so every change that refreshes the lines refreshes this too.
const details = useQuery({
  queryKey: ['statement_lines', props.source, 'match', props.row.id] as const,
  queryFn: () => client.call('statement_match', { source: props.source, line: props.row.id }),
  enabled: open,
})
</script>

<template>
  <OPopover v-model:open="open" :label="t('import_bank.match.popover')">
    <template #trigger>
      <button
        type="button"
        class="match-badge"
        :aria-label="
          t('import_bank.match.aria', {
            matching: String(row.score?.matching ?? 0),
            available: String(row.score?.available ?? 0),
          })
        "
        @mouseenter="open = true"
      >
        <OBadge>{{
          t('import_bank.match.score', {
            matching: String(row.score?.matching ?? 0),
            available: String(row.score?.available ?? 0),
          })
        }}</OBadge>
      </button>
    </template>
    <MatchPopover
      v-if="details.data.value"
      :row="row"
      :details="details.data.value"
      :commodity="commodity"
      :category-name="categoryName"
      @choose="(c, s) => emit('choose', c, s)"
    />
    <p v-else>{{ t('import_bank.match.loading') }}</p>
  </OPopover>
</template>

<style scoped>
.match-badge {
  padding: 0;
  border: 0;
  background: none;
  font: inherit;
  cursor: pointer;
}
.match-badge:focus-visible {
  outline: var(--o-focus-ring);
  outline-offset: var(--o-focus-ring-offset);
}
</style>
