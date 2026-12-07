<script setup lang="ts">
import { LoaderCircle } from '@lucide/vue'
import { ref, useTemplateRef, watch } from 'vue'
import OIcon from './OIcon.vue'

const {
  variant = 'secondary',
  pending,
  disabled,
  type = 'button',
} = defineProps<{
  variant?: 'primary' | 'secondary' | 'ghost' | 'danger'
  pending?: boolean
  disabled?: boolean
  type?: 'button' | 'submit'
}>()

const el = useTemplateRef<HTMLButtonElement>('el')
const frozenWidth = ref<string | null>(null)

// The button keeps its width while the spinner replaces nothing of its label (§11).
watch(
  () => pending,
  (now) => {
    const width = el.value?.getBoundingClientRect().width ?? 0
    frozenWidth.value = now ? `${String(width)}px` : null
  },
)

function onClick(e: MouseEvent) {
  if (pending) {
    e.preventDefault()
    e.stopImmediatePropagation()
  }
}
</script>

<template>
  <button
    ref="el"
    class="o-button"
    :class="`o-button--${variant}`"
    :type="type"
    :disabled="disabled"
    :aria-busy="pending ? 'true' : undefined"
    :aria-disabled="pending ? 'true' : undefined"
    :style="frozenWidth ? { minWidth: frozenWidth } : undefined"
    @click.capture="onClick"
  >
    <OIcon v-if="pending" :icon="LoaderCircle" class="o-button__spinner" />
    <slot />
  </button>
</template>

<style scoped>
.o-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: var(--o-space-3);
  block-size: var(--o-control-height);
  padding-inline: var(--o-control-padding-x);
  border: 1px solid transparent;
  border-radius: var(--o-radius-md);
  font: inherit;
  font-size: var(--o-text-body);
  font-weight: var(--o-weight-semibold);
  cursor: pointer;
  transition: background-color var(--o-duration-fast) var(--o-ease-standard);
}
.o-button--primary {
  background: var(--o-color-accent);
  color: var(--o-color-on-accent);
}
.o-button--primary:hover {
  background: var(--o-color-accent-hover);
}
.o-button--secondary {
  background: var(--o-color-surface);
  border-color: var(--o-color-border-strong);
  color: var(--o-color-text);
}
.o-button--ghost {
  background: transparent;
  color: var(--o-color-text);
}
.o-button--secondary:hover,
.o-button--ghost:hover,
.o-button--danger:hover {
  background: var(--o-color-surface-hover);
}
.o-button--danger {
  background: var(--o-color-surface);
  border-color: var(--o-color-border-strong);
  color: var(--o-color-danger);
}
.o-button:disabled {
  color: var(--o-color-text-subtle);
  cursor: not-allowed;
}
/* Disabled reads as "flat and inactive": no accent fill, a dashed outline, muted text. */
.o-button--primary:disabled {
  background: var(--o-color-surface-sunken);
  border: 1px dashed var(--o-color-border-strong);
  color: var(--o-color-text-muted);
}
.o-button[aria-busy='true'] {
  cursor: progress;
}
.o-button__spinner {
  animation: o-spin calc(var(--o-duration-slow) * 4) linear infinite;
}
@keyframes o-spin {
  to {
    transform: rotate(1turn);
  }
}
@media (prefers-reduced-motion: reduce) {
  .o-button {
    transition: none;
  }
  .o-button__spinner {
    animation: none;
  }
}
@media (forced-colors: active) {
  .o-button {
    border-color: ButtonText;
  }
}
</style>
