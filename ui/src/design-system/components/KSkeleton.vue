<script setup lang="ts">
defineProps<{ rows: number }>()
</script>

<template>
  <div class="k-skeleton" aria-hidden="true">
    <div v-for="i in rows" :key="i" class="k-skeleton__row" />
  </div>
</template>

<style scoped>
.k-skeleton {
  display: flex;
  flex-direction: column;
}
.k-skeleton__row {
  block-size: var(--k-row-height);
  border-block-end: 1px solid var(--k-color-border-subtle);
  background: linear-gradient(var(--k-color-surface), var(--k-color-surface));
}
.k-skeleton__row::after {
  content: '';
  display: block;
  inline-size: 100%;
  block-size: var(--k-space-3);
  margin-block-start: var(--k-space-4);
  border-radius: var(--k-radius-sm);
  background: var(--k-color-surface-sunken);
}
</style>
