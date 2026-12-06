<script setup lang="ts">
import { RouterLink, type RouteLocationRaw } from 'vue-router'

defineProps<{ to?: RouteLocationRaw; href?: string }>()
</script>

<template>
  <RouterLink v-if="to" :to="to" class="o-link"><slot /></RouterLink>
  <a v-else :href="href" class="o-link"><slot /></a>
</template>

<style scoped>
.o-link {
  color: var(--o-color-accent);
  text-decoration: none;
}
.o-link:hover,
.o-link:focus-visible {
  text-decoration: underline;
}
</style>
