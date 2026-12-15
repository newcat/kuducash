<script setup lang="ts">
import { computed, provide, useId } from 'vue'
import { fieldKey } from './field'
import KFieldError from './KFieldError.vue'

const props = defineProps<{
  label: string
  hint?: string
  error?: string
  id?: string
  /**
   * The label is visually hidden, where a visible label stands nearby (a table's column
   * header, FEAT-REGISTER 5.10). It stays the control's accessible name.
   */
  hideLabel?: boolean
}>()

const auto = useId()
const controlId = computed(() => props.id ?? `field-${auto}`)
const hintId = `field-${auto}-hint`
const errorId = `field-${auto}-error`

provide(fieldKey, {
  get id() {
    return controlId.value
  },
  describedBy: computed(() => {
    const ids = [props.hint ? hintId : null, props.error ? errorId : null].filter(Boolean)
    return ids.length > 0 ? ids.join(' ') : undefined
  }),
  invalid: computed(() => Boolean(props.error)),
})
</script>

<template>
  <div class="k-field">
    <label class="k-field__label" :class="{ 'k-visually-hidden': hideLabel }" :for="controlId">{{
      label
    }}</label>
    <slot />
    <p v-if="hint" :id="hintId" class="k-field__hint">{{ hint }}</p>
    <div class="k-field__live" aria-live="polite">
      <KFieldError v-if="error" :id="errorId" class="k-field__error" silent>
        {{ error }}
      </KFieldError>
    </div>
  </div>
</template>

<style scoped>
.k-field {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-2);
  min-inline-size: 0;
}
.k-field__label {
  font-size: var(--k-text-body);
  line-height: var(--k-text-body-lh);
  font-weight: var(--k-weight-semibold);
  color: var(--k-color-text);
}
/* The live region must stay in the DOM so errors are announced, but while it is empty its
   flex gap would add blank space below the control; cancel that gap. */
.k-field__live:empty {
  margin-block-start: calc(-1 * var(--k-space-2));
}
.k-field__hint {
  margin: 0;
  font-size: var(--k-text-sm);
  line-height: var(--k-text-sm-lh);
  color: var(--k-color-text-muted);
}
</style>
