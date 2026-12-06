<script setup lang="ts">
defineProps<{ rows: number }>()
</script>

<template>
  <div class="o-skeleton" aria-hidden="true">
    <div v-for="i in rows" :key="i" class="o-skeleton__row" />
  </div>
</template>

<style scoped>
.o-skeleton {
  display: flex;
  flex-direction: column;
}
.o-skeleton__row {
  block-size: var(--o-row-height);
  border-block-end: 1px solid var(--o-color-border-subtle);
  background: linear-gradient(var(--o-color-surface), var(--o-color-surface));
}
.o-skeleton__row::after {
  content: '';
  display: block;
  inline-size: 100%;
  block-size: var(--o-space-3);
  margin-block-start: var(--o-space-4);
  border-radius: var(--o-radius-sm);
  background: var(--o-color-surface-sunken);
}
</style>
