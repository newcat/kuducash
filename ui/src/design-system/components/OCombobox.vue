<script setup lang="ts" generic="T extends string">
import { ChevronDown } from '@lucide/vue'
import {
  ComboboxAnchor,
  ComboboxContent,
  ComboboxEmpty,
  ComboboxGroup,
  ComboboxInput,
  ComboboxItem,
  ComboboxLabel,
  ComboboxPortal,
  ComboboxRoot,
  ComboboxTrigger,
  ComboboxVirtualizer,
} from 'reka-ui'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ComboOption } from './menu'
import OIcon from './OIcon.vue'

const props = defineProps<{
  options: readonly ComboOption<T>[]
  label: string
  placeholder?: string
  filter?: (q: string, o: ComboOption<T>) => boolean
  /** A disabled field keeps showing its value; its OField hint says why (UX-PRINCIPLES P8). */
  disabled?: boolean
}>()
const model = defineModel<T | null>({ required: true })
const { t } = useI18n()

/** Lists above this size render only visible options (§11). */
const VIRTUAL_ABOVE = 200
const search = ref('')
const filtered = computed(() => {
  const q = search.value.trim().toLocaleLowerCase()
  // The input shows the chosen option's label; that text alone isn't a search.
  const chosen = props.options.find((o) => o.value === model.value)?.label.toLocaleLowerCase()
  if (q === '' || q === chosen) return props.options
  const match =
    props.filter ?? ((s: string, o: ComboOption<T>) => o.label.toLocaleLowerCase().includes(s))
  return props.options.filter((o) => match(q, o))
})
const virtual = computed(() => props.options.length > VIRTUAL_ABOVE)
const groups = computed(() => {
  const out: { name: string | undefined; options: ComboOption<T>[] }[] = []
  for (const o of filtered.value) {
    const last = out.at(-1)
    if (last && last.name === o.group) last.options.push(o)
    else out.push({ name: o.group, options: [o] })
  }
  return out
})
const labelOf = (v: unknown) => props.options.find((o) => o.value === v)?.label ?? ''
</script>

<template>
  <ComboboxRoot
    v-model="model"
    :disabled="disabled ?? false"
    ignore-filter
    open-on-click
    reset-search-term-on-blur
  >
    <ComboboxAnchor class="o-combobox">
      <ComboboxInput
        v-model="search"
        class="o-combobox__input"
        :aria-label="label"
        :placeholder="placeholder"
        :display-value="labelOf"
      />
      <ComboboxTrigger class="o-combobox__trigger" tabindex="-1">
        <OIcon :icon="ChevronDown" />
      </ComboboxTrigger>
    </ComboboxAnchor>
    <ComboboxPortal>
      <ComboboxContent class="o-combobox__content" position="popper" :side-offset="4">
        <div data-viewport class="o-combobox__viewport">
          <ComboboxEmpty class="o-combobox__empty">{{ t('ds.combobox.empty') }}</ComboboxEmpty>
          <ComboboxVirtualizer
            v-if="virtual"
            v-slot="{ option }"
            :options="filtered as ComboOption<T>[]"
            :estimate-size="36"
            :text-content="(o: ComboOption<T>) => o.label"
          >
            <ComboboxItem
              :value="option.value"
              :disabled="option.disabled ?? false"
              class="o-combobox__item"
              :style="{
                paddingInlineStart: `calc(var(--o-control-padding-x) + var(--o-space-5) * ${String(option.depth ?? 0)})`,
              }"
            >
              {{ option.label }}
            </ComboboxItem>
          </ComboboxVirtualizer>
          <template v-else>
            <ComboboxGroup v-for="(g, gi) in groups" :key="gi">
              <ComboboxLabel v-if="g.name" class="o-combobox__group">{{ g.name }}</ComboboxLabel>
              <ComboboxItem
                v-for="o in g.options"
                :key="o.value"
                :value="o.value"
                :disabled="o.disabled ?? false"
                class="o-combobox__item"
                :style="{
                  paddingInlineStart: `calc(var(--o-control-padding-x) + var(--o-space-5) * ${String(o.depth ?? 0)})`,
                }"
              >
                <span>{{ o.label }}</span>
                <span v-if="o.hint" class="o-combobox__hint">{{ o.hint }}</span>
              </ComboboxItem>
            </ComboboxGroup>
          </template>
        </div>
      </ComboboxContent>
    </ComboboxPortal>
  </ComboboxRoot>
</template>

<style>
.o-combobox {
  display: inline-flex;
  align-items: center;
  block-size: var(--o-control-height);
  border: 1px solid var(--o-color-border-strong);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface);
}
.o-combobox__input {
  flex: 1;
  min-inline-size: 0;
  block-size: 100%;
  padding-inline: var(--o-control-padding-x);
  border: 0;
  background: transparent;
  color: var(--o-color-text);
  font: inherit;
  font-size: var(--o-text-body);
}
.o-combobox__trigger {
  display: grid;
  place-items: center;
  block-size: 100%;
  padding-inline: var(--o-space-3);
  border: 0;
  background: transparent;
  color: var(--o-color-text-muted);
}
.o-combobox__content {
  z-index: var(--o-layer-popover);
  inline-size: var(--reka-combobox-trigger-width);
  box-sizing: border-box;
  max-block-size: calc(var(--o-row-height) * 10);
  overflow: auto;
  padding: var(--o-space-2);
  border: 1px solid var(--o-color-border);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface-raised);
  box-shadow: var(--o-shadow-popover);
}
/* A plain element, not ComboboxViewport: that one injects an inline <style>, which the CSP
   blocks (NFR-SECURITY 6.1). */
.o-combobox__viewport {
  max-block-size: calc(var(--o-row-height) * 10);
  overflow-y: auto;
}
.o-combobox__item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--o-space-4);
  block-size: var(--o-row-height);
  padding-inline-end: var(--o-control-padding-x);
  border-radius: var(--o-radius-sm);
  cursor: pointer;
  outline: none;
}
.o-combobox__item[data-highlighted] {
  background: var(--o-color-surface-hover);
}
.o-combobox__item[data-disabled] {
  color: var(--o-color-text-subtle);
}
.o-combobox__group {
  padding: var(--o-space-3) var(--o-control-padding-x) var(--o-space-2);
  font-size: var(--o-text-xs);
  line-height: var(--o-text-xs-lh);
  font-weight: var(--o-weight-semibold);
  color: var(--o-color-text-muted);
}
.o-combobox__hint,
.o-combobox__empty {
  color: var(--o-color-text-subtle);
  font-size: var(--o-text-sm);
}
.o-combobox__empty {
  padding: var(--o-space-3) var(--o-control-padding-x);
}
</style>
