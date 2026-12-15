<script setup lang="ts">
import { RouterLink, type RouteLocationRaw } from 'vue-router'

defineProps<{ to?: RouteLocationRaw; href?: string }>()
</script>

<template>
  <RouterLink v-if="to" :to="to" class="k-link"><slot /></RouterLink>
  <a v-else :href="href" class="k-link"><slot /></a>
</template>

<style scoped>
.k-link {
  color: var(--k-color-accent);
  text-decoration: none;
}
.k-link:hover,
.k-link:focus-visible {
  text-decoration: underline;
}
</style>
