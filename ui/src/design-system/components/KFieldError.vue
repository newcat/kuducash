<script setup lang="ts">
import { CircleAlert } from '@lucide/vue'
import KIcon from './KIcon.vue'

defineProps<{
  /** Inside KField, which owns the live region. */
  silent?: boolean
}>()
</script>

<template>
  <!-- Announced politely, never as an alert while typing (§11). -->
  <div class="k-field-error" :aria-live="silent ? undefined : 'polite'">
    <KIcon :icon="CircleAlert" />
    <span><slot /></span>
  </div>
</template>

<style scoped>
.k-field-error {
  display: flex;
  align-items: flex-start;
  gap: var(--k-space-2);
  color: var(--k-color-danger);
  font-size: var(--k-text-sm);
  line-height: var(--k-text-sm-lh);
}
</style>
