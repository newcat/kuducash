<script setup lang="ts" generic="T extends string">
import { Check, ChevronDown } from '@lucide/vue'
import {
  AutocompleteAnchor,
  AutocompleteContent,
  AutocompleteInput,
  AutocompleteItem,
  AutocompletePortal,
  AutocompleteRoot,
  ComboboxAnchor,
  ComboboxContent,
  ComboboxEmpty,
  ComboboxGroup,
  ComboboxInput,
  ComboboxItem,
  ComboboxItemIndicator,
  ComboboxLabel,
  ComboboxPortal,
  ComboboxRoot,
  ComboboxTrigger,
  ComboboxVirtualizer,
} from 'reka-ui'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { markListKey, optionPath, type ComboAction, type ComboOption } from './menu'
import KIcon from './KIcon.vue'

const props = defineProps<{
  options: readonly ComboOption<T>[]
  label: string
  placeholder?: string
  filter?: (q: string, o: ComboOption<T>) => boolean
  /** A disabled field keeps showing its value; its KField hint says why (UX-PRINCIPLES P8). */
  disabled?: boolean
  /** Actions listed after the matching options, for the current search text. */
  create?: (query: string) => readonly ComboAction[]
  /**
   * The model is the typed text itself and the options are suggestions for it
   * (FEAT-REGISTER 5.2.3); the caller filters them.
   */
  freeText?: boolean
}>()
const model = defineModel<T | null>({ required: true })
const emit = defineEmits<{
  create: [id: string, query: string]
  /** freeText: a suggestion was chosen (click, Enter or Tab), not typed. */
  pick: [value: T]
}>()
const { t } = useI18n()

/** Lists above this size render only visible options (§11). */
const VIRTUAL_ABOVE = 200
/** The value of an action item; never a real option's value. */
const ACTION = '\u0000action:'
const search = ref('')
const open = ref(false)
/** Tree options (UX-DESIGN-SYSTEM 11): a tree of names while browsing, name and path while searching. */
const isTree = computed(() => props.options.some((o) => o.path !== undefined))
const chosen = computed(() => props.options.find((o) => o.value === model.value) ?? null)
/**
 * The closed field's text: a tree option's name, followed by its parent's name when another
 * option has the same name ("Sonstiges (Wohnen)").
 */
function displayOf(o: ComboOption<T>): string {
  if (!o.path) return o.label
  const twin = props.options.some((x) => x !== o && !x.heading && x.label === o.label)
  return twin ? `${o.label} (${o.path.split(' › ').at(-1) ?? ''})` : o.label
}
const chosenLabel = computed(() =>
  chosen.value === null ? null : displayOf(chosen.value).toLocaleLowerCase(),
)
/** The search text, unless it only shows the chosen option's label. */
const query = computed(() => {
  const q = search.value.trim().toLocaleLowerCase()
  return q === chosenLabel.value ? '' : q
})
const filtered = computed(() => {
  const q = query.value
  if (q === '') return props.options.filter((o) => !o.untilTyped)
  // A tree option matches by its name or any ancestor's name.
  const match =
    props.filter ??
    ((s: string, o: ComboOption<T>) => optionPath(o).toLocaleLowerCase().includes(s))
  return props.options.filter((o) => !o.heading && match(q, o))
})
/** A tree option's accessible name: its full path, and its hint ("Hidden"), which aria-label hides. */
const accessibleName = (o: ComboOption<T>) =>
  o.hint ? `${optionPath(o)}, ${o.hint}` : optionPath(o)
/** Searching a tree lists name and path, flat; browsing it lists names, indented. */
const searchingTree = computed(() => isTree.value && query.value !== '')
const indent = (o: ComboOption<T>) =>
  searchingTree.value
    ? {}
    : {
        paddingInlineStart: `calc(var(--k-control-padding-x) + var(--k-space-5) * ${String(o.depth ?? 0)})`,
      }
// Text that only shows the chosen option (even "Sonstiges (Wohnen)") is no query: no actions.
const actions = computed(() => props.create?.(query.value === '' ? '' : search.value.trim()) ?? [])
const virtual = computed(() => props.options.length > VIRTUAL_ABOVE && actions.value.length === 0)
const groups = computed(() => {
  const out: { name: string | undefined; options: ComboOption<T>[] }[] = []
  for (const o of filtered.value) {
    const last = out.at(-1)
    if (last && last.name === o.group) last.options.push(o)
    else out.push({ name: o.group, options: [o] })
  }
  return out
})
const labelOf = (v: unknown) => {
  const o = props.options.find((x) => x.value === v)
  return o ? displayOf(o) : ''
}

// vue-tsc needs this cast; ESLint's view of the generic calls it unnecessary.
// eslint-disable-next-line @typescript-eslint/no-unnecessary-type-assertion
const asT = (v: string): T => v as T

/** The chosen value: an action runs and leaves the model as it was. */
const selected = computed<string | null>({
  get: () => model.value,
  set: (v) => {
    if (v !== null && v.startsWith(ACTION)) {
      emit('create', v.slice(ACTION.length), search.value.trim())
      return
    }
    model.value = v === null ? null : asT(v)
  },
})

// An open list owns Enter and Esc: they choose or close, and must not also save or discard
// the row around the field (M7b plan, Global Constraints). The state is read in the capture
// phase, before the list handles the key and closes.
function noteOpen(e: KeyboardEvent) {
  // A freeText list without suggestions is closed, however Reka's open state reads.
  const shown = props.freeText ? freeOpen.value : open.value
  if (!shown || (e.key !== 'Enter' && e.key !== 'Escape')) return
  markListKey(e)
  // Enter before Reka highlighted anything still takes the first match (see optionToTake).
  if (e.key === 'Enter' && !props.freeText && highlightedOption.value === null) {
    const take = optionToTake()
    if (take !== null) {
      e.preventDefault()
      selected.value = take
      open.value = false
    }
  }
}

// Tab while the list is open takes the highlighted option, like a click (FEAT-REGISTER-AC2).
const highlightedOption = ref<string | null>(null)
function onOptionHighlight(p: { value: unknown } | undefined) {
  highlightedOption.value = typeof p?.value === 'string' ? p.value : null
}
/**
 * The option Tab or Enter takes: the highlighted one, or the first match of a typed query.
 * Reka highlights the first match only once the popup's items are mounted, which a slow
 * machine may not have done by the next key.
 */
function optionToTake(): string | null {
  if (open.value && highlightedOption.value !== null) return highlightedOption.value
  // Typed text that isn't the chosen option's label is a choice still to make, whether or
  // not the list has caught up with the typing yet. Only an option: an action (Create
  // category…) runs only when chosen on purpose (FEAT-REGISTER-AC9).
  if (query.value === '') return null
  return filtered.value.find((o) => !o.disabled && !o.heading)?.value ?? null
}
function onTab(e: KeyboardEvent) {
  if (e.key !== 'Tab') return
  const take = optionToTake()
  // Tab moves on; it never runs an action, even a highlighted one (FEAT-REGISTER-AC9).
  if (take === null || take.startsWith(ACTION)) return
  selected.value = take
  open.value = false
}

// freeText
const text = computed<string>({
  get: () => model.value ?? '',
  set: (v) => {
    model.value = asT(v)
  },
})
const highlighted = ref<string | null>(null)
const freeOpen = computed({
  get: () => open.value && props.options.length > 0,
  set: (v: boolean) => {
    open.value = v
  },
})
function onHighlight(p: { value: string } | undefined) {
  highlighted.value = p?.value ?? null
}
function pick(value: T) {
  model.value = value
  emit('pick', value)
}
function onFreeKeydown(e: KeyboardEvent) {
  if (e.key === 'Tab' && freeOpen.value && highlighted.value !== null) {
    pick(asT(highlighted.value))
    open.value = false
  }
}
</script>

<template>
  <AutocompleteRoot
    v-if="freeText"
    v-model="text"
    v-model:open="freeOpen"
    :disabled="disabled ?? false"
    ignore-filter
    @highlight="onHighlight"
  >
    <AutocompleteAnchor class="k-combobox" @keydown.capture="noteOpen">
      <AutocompleteInput
        class="k-combobox__input"
        :aria-label="label"
        :placeholder="placeholder"
        @keydown="onFreeKeydown"
      />
    </AutocompleteAnchor>
    <AutocompletePortal>
      <AutocompleteContent class="k-combobox__content" position="popper" :side-offset="4">
        <div data-viewport class="k-combobox__viewport">
          <AutocompleteItem
            v-for="o in options"
            :key="o.value"
            :value="o.value"
            class="k-combobox__item"
            @select="pick(o.value)"
          >
            <span>{{ o.label }}</span>
            <span v-if="o.hint" class="k-combobox__hint">{{ o.hint }}</span>
          </AutocompleteItem>
        </div>
      </AutocompleteContent>
    </AutocompletePortal>
  </AutocompleteRoot>
  <ComboboxRoot
    v-else
    v-model="selected"
    v-model:open="open"
    :disabled="disabled ?? false"
    ignore-filter
    open-on-click
    reset-search-term-on-blur
    @highlight="onOptionHighlight"
  >
    <ComboboxAnchor class="k-combobox" @keydown.capture="noteOpen">
      <ComboboxInput
        v-model="search"
        class="k-combobox__input"
        :aria-label="label"
        :placeholder="placeholder"
        :display-value="labelOf"
        :title="isTree && chosen ? optionPath(chosen) : undefined"
        @keydown="onTab"
      />
      <ComboboxTrigger
        class="k-combobox__trigger"
        tabindex="-1"
        :aria-label="t('ds.combobox.show')"
      >
        <KIcon :icon="ChevronDown" />
      </ComboboxTrigger>
    </ComboboxAnchor>
    <ComboboxPortal>
      <ComboboxContent
        class="k-combobox__content"
        :class="{ 'k-combobox__content--virtual': virtual }"
        position="popper"
        align="start"
        :side-offset="4"
      >
        <div data-viewport class="k-combobox__viewport">
          <ComboboxEmpty class="k-combobox__empty">{{ t('ds.combobox.empty') }}</ComboboxEmpty>
          <ComboboxVirtualizer
            v-if="virtual"
            v-slot="{ option }"
            :options="filtered as ComboOption<T>[]"
            :estimate-size="searchingTree ? 54 : 36"
            :text-content="(o: ComboOption<T>) => o.label"
          >
            <ComboboxItem
              :value="option.value"
              :disabled="(option.disabled || option.heading) ?? false"
              class="k-combobox__item"
              :class="[
                searchingTree ? 'k-combobox__item--two' : 'k-combobox__item--single',
                { 'k-combobox__heading': option.heading },
              ]"
              :title="optionPath(option)"
              :aria-label="isTree ? accessibleName(option) : undefined"
              :style="indent(option)"
            >
              <span class="k-option-check-slot"
                ><ComboboxItemIndicator class="k-option-check"
                  ><KIcon :icon="Check" /></ComboboxItemIndicator
              ></span>
              <span class="k-combobox__text">
                <span class="k-combobox__label">{{ option.label }}</span>
                <span v-if="searchingTree && option.path" class="k-combobox__path">{{
                  option.path
                }}</span>
              </span>
            </ComboboxItem>
          </ComboboxVirtualizer>
          <template v-else>
            <ComboboxGroup v-for="(g, gi) in groups" :key="gi">
              <ComboboxLabel v-if="g.name" class="k-combobox__group">{{ g.name }}</ComboboxLabel>
              <ComboboxItem
                v-for="o in g.options"
                :key="o.value"
                :value="o.value"
                :disabled="(o.disabled || o.heading) ?? false"
                class="k-combobox__item"
                :class="{ 'k-combobox__heading': o.heading }"
                :aria-label="isTree ? accessibleName(o) : undefined"
                :style="indent(o)"
              >
                <span class="k-option-check-slot"
                  ><ComboboxItemIndicator class="k-option-check"
                    ><KIcon :icon="Check" /></ComboboxItemIndicator
                ></span>
                <span class="k-combobox__text">
                  <span class="k-combobox__label">{{ o.label }}</span>
                  <span v-if="searchingTree && o.path" class="k-combobox__path">{{ o.path }}</span>
                </span>
                <span v-if="o.hint" class="k-combobox__hint">{{ o.hint }}</span>
              </ComboboxItem>
            </ComboboxGroup>
            <ComboboxGroup v-if="actions.length > 0">
              <ComboboxItem
                v-for="a in actions"
                :key="a.id"
                :value="ACTION + a.id"
                class="k-combobox__item k-combobox__action"
              >
                {{ a.label }}
              </ComboboxItem>
            </ComboboxGroup>
          </template>
        </div>
      </ComboboxContent>
    </ComboboxPortal>
  </ComboboxRoot>
</template>

<style>
.k-combobox {
  display: inline-flex;
  align-items: center;
  block-size: var(--k-control-height);
  border: 1px solid var(--k-color-border-strong);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface);
}
.k-combobox__input {
  flex: 1;
  min-inline-size: 0;
  block-size: 100%;
  padding-inline: var(--k-control-padding-x);
  border: 0;
  background: transparent;
  color: var(--k-color-text);
  font: inherit;
  font-size: var(--k-text-body);
}
.k-combobox__trigger {
  display: grid;
  place-items: center;
  block-size: 100%;
  padding-inline: var(--k-space-3);
  border: 0;
  background: transparent;
  color: var(--k-color-text-muted);
}
.k-combobox__content {
  z-index: var(--k-layer-popover);
  /* At least the trigger wide, wider to fit the longest option, up to the maximum. */
  min-inline-size: var(--reka-combobox-trigger-width);
  inline-size: max-content;
  max-inline-size: min(
    var(--k-popup-max-inline-size),
    var(--reka-combobox-content-available-width)
  );
  box-sizing: border-box;
  max-block-size: calc(var(--k-row-height) * 10);
  overflow: auto;
  padding: var(--k-space-2);
  border: 1px solid var(--k-color-border);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface-raised);
  box-shadow: var(--k-shadow-popover);
}
/* A virtualised list renders only some rows, so its content can't be measured: it takes the
   maximum width instead (its rows cut long labels with an ellipsis). */
.k-combobox__content--virtual {
  inline-size: min(var(--k-popup-max-inline-size), var(--reka-combobox-content-available-width));
}
/* A plain element, not ComboboxViewport: that one injects an inline <style>, which the CSP
   blocks (NFR-SECURITY 6.1). */
.k-combobox__viewport {
  max-block-size: calc(var(--k-row-height) * 10);
  overflow-y: auto;
}
.k-combobox__item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--k-space-4);
  /* Long labels wrap and the item grows to fit, so items never overlap. */
  min-block-size: var(--k-row-height);
  box-sizing: border-box;
  padding-block: var(--k-space-2);
  padding-inline-end: var(--k-control-padding-x);
  overflow-wrap: anywhere;
  border-radius: var(--k-radius-sm);
  cursor: pointer;
  outline: none;
}
.k-combobox__text {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-inline-size: 0;
}
.k-combobox__path {
  color: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
  line-height: var(--k-text-sm-lh);
}
.k-combobox__item.k-combobox__heading[data-disabled] {
  color: var(--k-color-text-muted);
  cursor: default;
}
.k-combobox__item[data-state='checked'] {
  font-weight: var(--k-weight-semibold);
}
/* The virtualised list places items at a fixed pitch (Reka doesn't measure them), so its
   items stay one line high and cut long labels with an ellipsis; the full label is the
   item's title. */
.k-combobox__item--single,
.k-combobox__item--two {
  /* Placed absolutely by the virtualiser: span the list, so the highlight fills the row. */
  inline-size: 100%;
}
.k-combobox__item--single {
  block-size: var(--k-row-height);
  padding-block: 0;
}
/* A virtualised search of tree options: two lines, name and path, each cut alike. */
.k-combobox__item--two {
  block-size: calc(var(--k-row-height) + var(--k-text-sm-lh));
  padding-block: 0;
}
.k-combobox__item--single .k-combobox__label,
.k-combobox__item--two .k-combobox__label,
.k-combobox__item--two .k-combobox__path {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.k-combobox__action {
  color: var(--k-color-accent);
}
.k-combobox__item[data-disabled] {
  color: var(--k-color-text-subtle);
}
.k-combobox__group {
  padding: var(--k-space-3) var(--k-control-padding-x) var(--k-space-2);
  font-size: var(--k-text-xs);
  line-height: var(--k-text-xs-lh);
  font-weight: var(--k-weight-semibold);
  color: var(--k-color-text-muted);
}
.k-combobox__hint {
  flex-shrink: 0;
}
.k-combobox__hint,
.k-combobox__empty {
  color: var(--k-color-text-subtle);
  font-size: var(--k-text-sm);
}
.k-combobox__empty {
  padding: var(--k-space-3) var(--k-control-padding-x);
}
</style>
