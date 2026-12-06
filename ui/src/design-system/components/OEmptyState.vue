<script setup lang="ts">
import { useSlots } from 'vue'

defineProps<{ title: string; text: string }>()
const slots = useSlots()

// An empty state always offers a way forward (UX-PRINCIPLES P8, AC11).
if (import.meta.env.DEV && !slots.actions) {
  console.warn('OEmptyState needs at least one action in its actions slot')
}
</script>

<template>
  <section class="o-empty-state">
    <h2 class="o-empty-state__title">{{ title }}</h2>
    <p class="o-empty-state__text">{{ text }}</p>
    <div class="o-empty-state__actions"><slot name="actions" /></div>
  </section>
</template>

<style scoped>
.o-empty-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--o-space-4);
  padding: var(--o-space-8) var(--o-space-6);
  text-align: center;
}
.o-empty-state__title {
  margin: 0;
  font-size: var(--o-text-lg);
  line-height: var(--o-text-lg-lh);
  font-weight: var(--o-weight-semibold);
}
.o-empty-state__text {
  margin: 0;
  max-inline-size: var(--o-measure);
  color: var(--o-color-text-muted);
}
.o-empty-state__actions {
  display: flex;
  gap: var(--o-space-3);
}
</style>
