<script setup lang="ts" generic="T extends string">
import { TabsContent, TabsList, TabsRoot, TabsTrigger } from 'reka-ui'

defineProps<{ tabs: readonly { value: T; label: string }[]; label?: string }>()
const model = defineModel<T>({ required: true })
</script>

<template>
  <!-- Manual activation: arrows move focus, Enter or Space activates (§11). -->
  <TabsRoot v-model="model" activation-mode="manual" class="k-tabs">
    <TabsList class="k-tabs__list" :aria-label="label">
      <TabsTrigger v-for="tab in tabs" :key="tab.value" :value="tab.value" class="k-tabs__tab">
        {{ tab.label }}
      </TabsTrigger>
    </TabsList>
    <TabsContent v-for="tab in tabs" :key="tab.value" :value="tab.value">
      <slot :name="tab.value" />
    </TabsContent>
  </TabsRoot>
</template>

<style scoped>
.k-tabs__list {
  display: flex;
  gap: var(--k-space-2);
  border-block-end: 1px solid var(--k-color-border-subtle);
}
.k-tabs__tab {
  padding: var(--k-space-3) var(--k-space-4);
  border: 0;
  border-block-end: var(--k-space-1) solid transparent;
  background: transparent;
  color: var(--k-color-text-muted);
  font: inherit;
  cursor: pointer;
}
.k-tabs__tab[data-state='active'] {
  border-block-end-color: var(--k-color-accent);
  color: var(--k-color-text);
  font-weight: var(--k-weight-semibold);
}
/* A transparent border becomes visible under forced colours: only the active tab keeps one. */
@media (forced-colors: active) {
  .k-tabs__tab {
    border-block-end-color: Canvas;
  }
  .k-tabs__tab[data-state='active'] {
    border-block-end-color: Highlight;
  }
}
</style>
