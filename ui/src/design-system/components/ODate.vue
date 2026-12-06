<script setup lang="ts">
import { computed } from 'vue'
import type { DateText } from '@/api/generated/types'
import { useFormat } from '@/i18n/context'
import { formatDate, type DateStyle } from '@/i18n/format/date'

// Not `style`: that name is Vue's style attribute.
const { value, dateStyle = 'short' } = defineProps<{ value: DateText; dateStyle?: DateStyle }>()
const ctx = useFormat()
const text = computed(() => formatDate(value, ctx.value, dateStyle))
/** Dates have the long style as accessible text (NFR-I18N 6.5). */
const long = computed(() => formatDate(value, ctx.value, 'long'))
</script>

<template>
  <time class="o-date" :datetime="value">
    <span aria-hidden="true">{{ text }}</span>
    <span class="o-visually-hidden">{{ long }}</span>
  </time>
</template>

<style scoped>
.o-date {
  font-variant-numeric: var(--o-font-numeric);
  white-space: nowrap;
}
</style>
