<script setup lang="ts">
import type { Component } from 'vue'

const { size = 'sm', label } = defineProps<{
  icon: Component
  size?: 'sm' | 'md'
  /** Without a label the icon is decorative and hidden (§10.2). */
  label?: string
}>()
</script>

<template>
  <component
    :is="icon"
    class="o-icon"
    :class="`o-icon--${size}`"
    :stroke-width="1.5"
    :aria-hidden="label ? undefined : 'true'"
    :aria-label="label"
    :role="label ? 'img' : undefined"
    focusable="false"
  />
</template>

<style scoped>
.o-icon {
  flex: none;
  color: currentColor;
}
.o-icon--sm {
  inline-size: var(--o-icon-sm);
  block-size: var(--o-icon-sm);
}
.o-icon--md {
  inline-size: var(--o-icon-md);
  block-size: var(--o-icon-md);
}
</style>
