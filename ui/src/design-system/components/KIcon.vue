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
    class="k-icon"
    :class="`k-icon--${size}`"
    :stroke-width="1.5"
    :aria-hidden="label ? undefined : 'true'"
    :aria-label="label"
    :role="label ? 'img' : undefined"
    focusable="false"
  />
</template>

<style scoped>
.k-icon {
  flex: none;
  color: currentColor;
}
.k-icon--sm {
  inline-size: var(--k-icon-sm);
  block-size: var(--k-icon-sm);
}
.k-icon--md {
  inline-size: var(--k-icon-md);
  block-size: var(--k-icon-md);
}
</style>
