<script setup lang="ts">
import { Sparkles } from '@lucide/vue'
import { useI18n } from 'vue-i18n'
import type { SuggestionLevelDto } from '@/api/generated/types'
import OBadge from '@/design-system/components/OBadge.vue'
import OIcon from '@/design-system/components/OIcon.vue'

/**
 * The marker of a suggested category (FEAT-IMPORT-RULES 6.2): the sparkles icon and "Suggested"
 * or "Check", in the neutral tone because a suggestion to check isn't an error. Screen
 * readers hear the category with it ("Groceries, suggested, check") instead of the badge.
 */
defineProps<{ level: SuggestionLevelDto; category: string }>()
const { t } = useI18n()
</script>

<template>
  <span class="suggestion">
    <OBadge aria-hidden="true">
      <span class="suggestion__text"
        ><OIcon :icon="Sparkles" />{{
          t(level === 'check' ? 'import_bank.suggestion.check' : 'import_bank.suggestion.suggested')
        }}</span
      >
    </OBadge>
    <span class="o-visually-hidden">{{
      t(
        level === 'check'
          ? 'import_bank.suggestion.aria_check'
          : 'import_bank.suggestion.aria_suggested',
        { category },
      )
    }}</span>
  </span>
</template>

<style scoped>
.suggestion__text {
  display: inline-flex;
  align-items: center;
  gap: var(--o-space-1);
}
</style>
