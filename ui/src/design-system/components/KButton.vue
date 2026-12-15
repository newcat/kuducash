<script setup lang="ts">
import { LoaderCircle } from '@lucide/vue'
import { ref, useTemplateRef, watch } from 'vue'
import KIcon from './KIcon.vue'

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
    class="k-button"
    :class="`k-button--${variant}`"
    :type="type"
    :disabled="disabled"
    :aria-busy="pending ? 'true' : undefined"
    :aria-disabled="pending ? 'true' : undefined"
    :style="frozenWidth ? { minWidth: frozenWidth } : undefined"
    @click.capture="onClick"
  >
    <KIcon v-if="pending" :icon="LoaderCircle" class="k-button__spinner" />
    <slot />
  </button>
</template>

<style scoped>
.k-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: var(--k-space-3);
  block-size: var(--k-control-height);
  padding-inline: var(--k-control-padding-x);
  border: 1px solid transparent;
  border-radius: var(--k-radius-md);
  font: inherit;
  font-size: var(--k-text-body);
  font-weight: var(--k-weight-semibold);
  cursor: pointer;
  transition: background-color var(--k-duration-fast) var(--k-ease-standard);
}
.k-button--primary {
  background: var(--k-color-accent);
  color: var(--k-color-on-accent);
}
.k-button--primary:hover {
  background: var(--k-color-accent-hover);
}
.k-button--secondary {
  background: var(--k-color-surface);
  border-color: var(--k-color-border-strong);
  color: var(--k-color-text);
}
.k-button--ghost {
  background: transparent;
  color: var(--k-color-text);
}
.k-button--secondary:hover,
.k-button--ghost:hover,
.k-button--danger:hover {
  background: var(--k-color-surface-hover);
}
.k-button--danger {
  background: var(--k-color-surface);
  border-color: var(--k-color-border-strong);
  color: var(--k-color-danger);
}
.k-button:disabled {
  color: var(--k-color-text-subtle);
  cursor: not-allowed;
}
/* Disabled reads as "flat and inactive": no accent fill, a dashed outline, muted text. */
.k-button--primary:disabled {
  background: var(--k-color-surface-sunken);
  border: 1px dashed var(--k-color-border-strong);
  color: var(--k-color-text-muted);
}
.k-button[aria-busy='true'] {
  cursor: progress;
}
.k-button__spinner {
  animation: k-spin calc(var(--k-duration-slow) * 4) linear infinite;
}
@keyframes k-spin {
  to {
    transform: rotate(1turn);
  }
}
@media (prefers-reduced-motion: reduce) {
  .k-button {
    transition: none;
  }
  .k-button__spinner {
    animation: none;
  }
}
@media (forced-colors: active) {
  .k-button {
    border-color: ButtonText;
  }
}
</style>
