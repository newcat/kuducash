<script setup lang="ts" generic="T extends string">
import { TabsContent, TabsList, TabsRoot, TabsTrigger } from 'reka-ui'

defineProps<{ tabs: readonly { value: T; label: string }[]; label?: string }>()
const model = defineModel<T>({ required: true })
</script>

<template>
  <!-- Manual activation: arrows move focus, Enter or Space activates (§11). -->
  <TabsRoot v-model="model" activation-mode="manual" class="o-tabs">
    <TabsList class="o-tabs__list" :aria-label="label">
      <TabsTrigger v-for="tab in tabs" :key="tab.value" :value="tab.value" class="o-tabs__tab">
        {{ tab.label }}
      </TabsTrigger>
    </TabsList>
    <TabsContent v-for="tab in tabs" :key="tab.value" :value="tab.value">
      <slot :name="tab.value" />
    </TabsContent>
  </TabsRoot>
</template>

<style scoped>
.o-tabs__list {
  display: flex;
  gap: var(--o-space-2);
  border-block-end: 1px solid var(--o-color-border-subtle);
}
.o-tabs__tab {
  padding: var(--o-space-3) var(--o-space-4);
  border: 0;
  border-block-end: var(--o-space-1) solid transparent;
  background: transparent;
  color: var(--o-color-text-muted);
  font: inherit;
  cursor: pointer;
}
.o-tabs__tab[data-state='active'] {
  border-block-end-color: var(--o-color-accent);
  color: var(--o-color-text);
  font-weight: var(--o-weight-semibold);
}
/* A transparent border becomes visible under forced colours: only the active tab keeps one. */
@media (forced-colors: active) {
  .o-tabs__tab {
    border-block-end-color: Canvas;
  }
  .o-tabs__tab[data-state='active'] {
    border-block-end-color: Highlight;
  }
}
</style>
