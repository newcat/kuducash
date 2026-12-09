<script setup lang="ts">
import { computed, provide, useId } from 'vue'
import { fieldKey } from './field'
import OFieldError from './OFieldError.vue'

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
  <div class="o-field">
    <label class="o-field__label" :class="{ 'o-visually-hidden': hideLabel }" :for="controlId">{{
      label
    }}</label>
    <slot />
    <p v-if="hint" :id="hintId" class="o-field__hint">{{ hint }}</p>
    <div class="o-field__live" aria-live="polite">
      <OFieldError v-if="error" :id="errorId" class="o-field__error" silent>
        {{ error }}
      </OFieldError>
    </div>
  </div>
</template>

<style scoped>
.o-field {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-2);
  min-inline-size: 0;
}
.o-field__label {
  font-size: var(--o-text-body);
  line-height: var(--o-text-body-lh);
  font-weight: var(--o-weight-semibold);
  color: var(--o-color-text);
}
/* The live region must stay in the DOM so errors are announced, but while it is empty its
   flex gap would add blank space below the control; cancel that gap. */
.o-field__live:empty {
  margin-block-start: calc(-1 * var(--o-space-2));
}
.o-field__hint {
  margin: 0;
  font-size: var(--o-text-sm);
  line-height: var(--o-text-sm-lh);
  color: var(--o-color-text-muted);
}
</style>
