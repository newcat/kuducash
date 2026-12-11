<script setup lang="ts" generic="T extends string">
import { Check, ChevronDown } from '@lucide/vue'
import {
  SelectContent,
  SelectItem,
  SelectItemIndicator,
  SelectItemText,
  SelectPortal,
  SelectRoot,
  SelectTrigger,
  SelectValue,
} from 'reka-ui'
import { computed, inject } from 'vue'
import { fieldKey } from './field'
import OIcon from './OIcon.vue'

const props = defineProps<{ options: readonly { value: T; label: string }[]; label: string }>()
const model = defineModel<T>({ required: true })
const field = inject(fieldKey, null)
// The trigger shows the label even before the list was ever opened.
const selected = computed(() => props.options.find((o) => o.value === model.value)?.label ?? '')
</script>

<template>
  <SelectRoot v-model="model">
    <SelectTrigger :id="field?.id" class="o-select" :aria-label="label">
      <SelectValue>{{ selected }}</SelectValue>
      <OIcon :icon="ChevronDown" />
    </SelectTrigger>
    <SelectPortal>
      <SelectContent class="o-select__content" position="popper" align="start" :side-offset="4">
        <div data-viewport class="o-select__viewport">
          <SelectItem v-for="o in options" :key="o.value" :value="o.value" class="o-select__item">
            <span class="o-option-check-slot">
              <SelectItemIndicator class="o-option-check"
                ><OIcon :icon="Check"
              /></SelectItemIndicator>
            </span>
            <SelectItemText>{{ o.label }}</SelectItemText>
          </SelectItem>
        </div>
      </SelectContent>
    </SelectPortal>
  </SelectRoot>
</template>

<style>
.o-select {
  display: inline-flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--o-space-3);
  min-inline-size: calc(var(--o-space-9) * 2);
  block-size: var(--o-control-height);
  padding-inline: var(--o-control-padding-x);
  border: 1px solid var(--o-color-border-strong);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface);
  color: var(--o-color-text);
  font: inherit;
  font-size: var(--o-text-body);
}
/* A plain element, not SelectViewport: that one injects an inline <style>, which the CSP
   blocks (NFR-SECURITY 6.1). Popper positioning doesn't need it. */
.o-select__viewport {
  max-block-size: calc(var(--o-control-height) * 10);
  overflow-y: auto;
}
.o-select__content {
  z-index: var(--o-layer-popover);
  /* At least the trigger wide, wider to fit the longest option, up to the maximum. */
  min-inline-size: var(--reka-select-trigger-width);
  inline-size: max-content;
  max-inline-size: min(var(--o-popup-max-inline-size), var(--reka-select-content-available-width));
  box-sizing: border-box;
  padding: var(--o-space-2);
  border: 1px solid var(--o-color-border);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface-raised);
  box-shadow: var(--o-shadow-popover);
}
.o-select__item {
  display: flex;
  align-items: center;
  /* Long labels wrap and the item grows to fit, so items never overlap. */
  min-block-size: var(--o-control-height);
  box-sizing: border-box;
  padding: var(--o-space-2) var(--o-control-padding-x);
  overflow-wrap: anywhere;
  border-radius: var(--o-radius-sm);
  cursor: pointer;
  outline: none;
}
.o-select__item[data-state='checked'] {
  font-weight: var(--o-weight-semibold);
}
</style>
