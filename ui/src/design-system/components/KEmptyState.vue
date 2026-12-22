<script setup lang="ts">
import { useSlots } from 'vue'

defineProps<{ title: string; text: string }>()
const slots = useSlots()

// An empty state always offers a way forward (UX-PRINCIPLES P8, AC11).
if (import.meta.env.DEV && !slots.actions) {
  console.warn('KEmptyState needs at least one action in its actions slot')
}
</script>

<template>
  <section class="k-empty-state">
    <h2 class="k-empty-state__title">{{ title }}</h2>
    <p class="k-empty-state__text">{{ text }}</p>
    <div class="k-empty-state__actions"><slot name="actions" /></div>
  </section>
</template>

<style scoped>
.k-empty-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--k-space-4);
  padding: var(--k-space-8) var(--k-space-6);
  text-align: center;
}
.k-empty-state__title {
  margin: 0;
  font-size: var(--k-text-lg);
  line-height: var(--k-text-lg-lh);
  font-weight: var(--k-weight-semibold);
}
.k-empty-state__text {
  margin: 0;
  max-inline-size: var(--k-measure);
  color: var(--k-color-text-muted);
}
.k-empty-state__actions {
  display: flex;
  align-items: center;
  gap: var(--k-space-3);
}
</style>
