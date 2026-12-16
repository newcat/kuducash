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
import { computed, inject, onBeforeUnmount, ref } from 'vue'
import { fieldKey } from './field'
import KIcon from './KIcon.vue'
import { nextTypeaheadMatch } from './typeahead'

const props = defineProps<{ options: readonly { value: T; label: string }[]; label: string }>()
const model = defineModel<T>({ required: true })
const field = inject(fieldKey, null)
// The trigger shows the label even before the list was ever opened.
const selected = computed(() => props.options.find((o) => o.value === model.value)?.label ?? '')

// Reka mounts a closed list's items out of view, so that letters typed on the closed field can
// find them. A long list (the reports' 240 months) then costs on every render, so the items are
// mounted only while the list is open, and the closed field's typeahead is done here.
const open = ref(false)
const TYPEAHEAD_MS = 1000
let search = ''
let searchTimer: ReturnType<typeof setTimeout> | undefined
function typeahead(e: KeyboardEvent) {
  if (open.value || e.key.length !== 1 || e.ctrlKey || e.altKey || e.metaKey) return
  // Space opens the list, unless it continues a search ("Last y").
  if (e.key === ' ' && search === '') return
  search += e.key
  clearTimeout(searchTimer)
  searchTimer = setTimeout(() => {
    search = ''
  }, TYPEAHEAD_MS)
  const current = props.options.findIndex((o) => o.value === model.value)
  const next = nextTypeaheadMatch(
    props.options.map((o) => o.label),
    current,
    search,
  )
  if (next !== undefined) model.value = (props.options[next] as { value: T }).value
}
onBeforeUnmount(() => {
  clearTimeout(searchTimer)
})
</script>

<template>
  <SelectRoot v-model="model" v-model:open="open">
    <SelectTrigger :id="field?.id" class="k-select" :aria-label="label" @keydown="typeahead">
      <SelectValue>{{ selected }}</SelectValue>
      <KIcon :icon="ChevronDown" />
    </SelectTrigger>
    <SelectPortal>
      <SelectContent class="k-select__content" position="popper" align="start" :side-offset="4">
        <div v-if="open" data-viewport class="k-select__viewport">
          <SelectItem v-for="o in options" :key="o.value" :value="o.value" class="k-select__item">
            <span class="k-option-check-slot">
              <SelectItemIndicator class="k-option-check"
                ><KIcon :icon="Check"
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
.k-select {
  display: inline-flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--k-space-3);
  min-inline-size: calc(var(--k-space-9) * 2);
  block-size: var(--k-control-height);
  padding-inline: var(--k-control-padding-x);
  border: 1px solid var(--k-color-border-strong);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface);
  color: var(--k-color-text);
  font: inherit;
  font-size: var(--k-text-body);
}
/* A plain element, not SelectViewport: that one injects an inline <style>, which the CSP
   blocks (NFR-SECURITY 6.1). Popper positioning doesn't need it. */
.k-select__viewport {
  max-block-size: calc(var(--k-control-height) * 10);
  overflow-y: auto;
}
.k-select__content {
  z-index: var(--k-layer-popover);
  /* At least the trigger wide, wider to fit the longest option, up to the maximum. */
  min-inline-size: var(--reka-select-trigger-width);
  inline-size: max-content;
  max-inline-size: min(var(--k-popup-max-inline-size), var(--reka-select-content-available-width));
  box-sizing: border-box;
  padding: var(--k-space-2);
  border: 1px solid var(--k-color-border);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface-raised);
  box-shadow: var(--k-shadow-popover);
}
.k-select__item {
  display: flex;
  align-items: center;
  /* Long labels wrap and the item grows to fit, so items never overlap. */
  min-block-size: var(--k-control-height);
  box-sizing: border-box;
  padding: var(--k-space-2) var(--k-control-padding-x);
  overflow-wrap: anywhere;
  border-radius: var(--k-radius-sm);
  cursor: pointer;
  outline: none;
}
.k-select__item[data-state='checked'] {
  font-weight: var(--k-weight-semibold);
}
</style>
