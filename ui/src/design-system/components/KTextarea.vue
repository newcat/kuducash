<script setup lang="ts">
import { computed, inject, nextTick, ref, useTemplateRef, watch } from 'vue'
import { fieldKey } from './field'
import { insertSpaces, nextTab, type TabState } from './textarea'

/**
 * A native `<textarea>` inside a KField. `Enter` inserts a line break. The `code` variant is for
 * source text: monospace, no spellcheck, a gutter of line numbers, `Tab` inserts two spaces,
 * `Escape` then `Tab` leaves, and one line can be highlighted (UX-DESIGN-SYSTEM, amendment 3).
 */
const props = withDefaults(
  defineProps<{
    rows?: number
    variant?: 'code'
    /** 1-based; marked in the gutter and the text, and scrolled into view. */
    highlightLine?: number | null
    /** The accessible name when the field has no KField label. */
    label?: string
  }>(),
  { rows: 4, highlightLine: null },
)
const model = defineModel<string>({ required: true })
const field = inject(fieldKey, null)
const el = useTemplateRef<HTMLTextAreaElement>('el')
const root = useTemplateRef<HTMLElement>('root')
const scrollTop = ref(0)
let tab: TabState = 'typing'

const code = computed(() => props.variant === 'code')
const lineCount = computed(() => model.value.split('\n').length)

function onKeydown(e: KeyboardEvent) {
  if (!code.value || e.isComposing) return
  const step = nextTab(tab, e.key, e.shiftKey)
  tab = step.state
  if (step.action !== 'insert' || e.ctrlKey || e.metaKey || e.altKey) return
  const area = e.target as HTMLTextAreaElement
  e.preventDefault()
  const next = insertSpaces(model.value, area.selectionStart, area.selectionEnd)
  model.value = next.value
  void nextTick(() => {
    area.value = next.value
    area.setSelectionRange(next.caret, next.caret)
  })
}

/** One line's height in px, measured on a gutter number (they share the text's line height). */
function lineHeight(): number {
  const h = root.value?.querySelector('.k-textarea__number')?.getBoundingClientRect().height ?? 0
  return h > 0 ? h : 20
}
function onScroll() {
  scrollTop.value = el.value?.scrollTop ?? 0
}
const bandStyle = computed(() => ({
  insetBlockStart: `calc(var(--k-textarea-pad) + ${String((props.highlightLine ?? 1) - 1)} * var(--k-textarea-lh) - ${String(scrollTop.value)}px)`,
}))

// Bring the highlighted line into view.
watch(
  () => props.highlightLine,
  async (line) => {
    await nextTick()
    const area = el.value
    if (!area || line === null) return
    const h = lineHeight()
    const top = (line - 1) * h
    if (top < area.scrollTop || top + h > area.scrollTop + area.clientHeight) {
      area.scrollTop = Math.max(top - area.clientHeight / 2, 0)
      onScroll()
    }
  },
  { immediate: true },
)
</script>

<template>
  <div ref="root" class="k-textarea" :class="{ 'k-textarea--code': code }">
    <div v-if="code" class="k-textarea__gutter" aria-hidden="true">
      <div
        class="k-textarea__numbers"
        :style="{ transform: `translateY(-${String(scrollTop)}px)` }"
      >
        <span
          v-for="n in lineCount"
          :key="n"
          class="k-textarea__number"
          :data-highlighted="n === highlightLine ? '' : undefined"
          >{{ n }}</span
        >
      </div>
    </div>
    <div class="k-textarea__body">
      <div
        v-if="code && highlightLine"
        class="k-textarea__band"
        :style="bandStyle"
        data-highlighted
        aria-hidden="true"
      />
      <textarea
        :id="field?.id"
        ref="el"
        v-model="model"
        class="k-textarea__input"
        :rows="rows"
        :spellcheck="code ? false : undefined"
        :autocapitalize="code ? 'off' : undefined"
        :aria-label="field ? undefined : label"
        :aria-describedby="field?.describedBy.value"
        :aria-invalid="field?.invalid.value ? 'true' : undefined"
        @keydown="onKeydown"
        @blur="tab = 'typing'"
        @scroll="onScroll"
      />
    </div>
  </div>
</template>

<style scoped>
.k-textarea {
  --k-textarea-pad: var(--k-space-2);
  --k-textarea-lh: var(--k-text-body-lh);
  display: flex;
  box-sizing: border-box;
  border: 1px solid var(--k-color-border-strong);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface);
  color: var(--k-color-text);
  font-size: var(--k-text-body);
  overflow: hidden;
}
.k-textarea:has([aria-invalid='true']) {
  border-color: var(--k-color-danger);
}
.k-textarea--code {
  font-family: var(--k-font-mono);
}
.k-textarea__gutter {
  flex: none;
  overflow: hidden;
  padding-block: var(--k-textarea-pad);
  padding-inline: var(--k-space-2);
  border-inline-end: 1px solid var(--k-color-border);
  background: var(--k-color-surface-sunken);
  color: var(--k-color-text-subtle);
  text-align: end;
  user-select: none;
}
/* No height of its own: the box is as tall as the text area, however many lines there are. */
.k-textarea__numbers {
  display: flex;
  flex-direction: column;
  block-size: 0;
}
.k-textarea__number {
  line-height: var(--k-textarea-lh);
  font-variant-numeric: tabular-nums;
}
.k-textarea__number[data-highlighted] {
  color: var(--k-color-danger);
  font-weight: var(--k-weight-semibold);
}
.k-textarea__body {
  position: relative;
  flex: 1;
  min-inline-size: 0;
}
.k-textarea__band {
  position: absolute;
  inset-inline: 0;
  block-size: var(--k-textarea-lh);
  background: var(--k-color-danger-bg);
  pointer-events: none;
}
.k-textarea__input {
  position: relative;
  box-sizing: border-box;
  inline-size: 100%;
  margin: 0;
  padding: var(--k-textarea-pad) var(--k-space-3);
  border: 0;
  background: transparent;
  color: inherit;
  font: inherit;
  line-height: var(--k-textarea-lh);
  resize: vertical;
}
.k-textarea__input:focus-visible {
  outline: var(--k-focus-ring);
  outline-offset: var(--k-focus-ring-offset-inset);
}
.k-textarea--code .k-textarea__input {
  white-space: pre;
  overflow-x: auto;
}
.k-textarea__input::placeholder {
  color: var(--k-color-text-subtle);
}
</style>
