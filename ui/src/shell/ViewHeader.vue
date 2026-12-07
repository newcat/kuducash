<script setup lang="ts">
import Banners from './Banners.vue'
import { onMounted, watch } from 'vue'
import { useShellStore } from '@/stores/shell'
import { announce } from './announce'
import { applyFocusRequest } from './focus'

/** The view header (UX-APP-SHELL 3.6): the page's only h1, at most one primary action, a menu. */
const props = defineProps<{ title: string; parentPath?: string }>()
const shell = useShellStore()

function publish() {
  shell.viewTitle = props.title
  announce(props.title)
}
onMounted(() => {
  publish()
  applyFocusRequest()
})
watch(() => props.title, publish)
</script>

<template>
  <header class="view-header">
    <div class="view-header__titles">
      <p v-if="parentPath" class="view-header__path">{{ parentPath }}</p>
      <h1 class="view-header__title" tabindex="-1">{{ title }}</h1>
    </div>
    <div class="view-header__actions">
      <slot name="primary" />
      <slot name="menu" />
    </div>
  </header>
  <Banners />
</template>

<style scoped>
.view-header {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  justify-content: space-between;
  gap: var(--o-space-4);
  padding-block-end: var(--o-space-5);
}
.view-header__titles {
  min-inline-size: 0;
}
.view-header__path {
  margin: 0;
  color: var(--o-color-text-muted);
  font-size: var(--o-text-sm);
  line-height: var(--o-text-sm-lh);
}
.view-header__title {
  margin: 0;
  font-size: var(--o-text-xl);
  line-height: var(--o-text-xl-lh);
  font-weight: var(--o-weight-semibold);
  overflow-wrap: anywhere;
}
.view-header__title:focus-visible {
  outline: var(--o-focus-ring);
  outline-offset: var(--o-focus-ring-offset);
}
.view-header__actions {
  display: flex;
  align-items: center;
  gap: var(--o-space-2);
}
</style>
