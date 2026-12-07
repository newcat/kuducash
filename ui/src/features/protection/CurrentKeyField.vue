<script setup lang="ts">
import { Eye, EyeOff } from '@lucide/vue'
import { ref, useId, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import OFieldError from '@/design-system/components/OFieldError.vue'
import OIconButton from '@/design-system/components/OIconButton.vue'

/**
 * The current passphrase (or recovery key) asked for before a protection change. The text
 * lives only in the input; read it with `value()` and empty it with `clear()`.
 */
defineProps<{ label: string; error?: string | null; readonly?: boolean }>()
const filled = defineModel<boolean>('filled', { default: false })
const { t } = useI18n()
const id = useId()
const shown = ref(false)
const input = useTemplateRef<HTMLInputElement>('input')

defineExpose({
  value: (): string => input.value?.value ?? '',
  clear(): void {
    if (input.value) input.value.value = ''
    filled.value = false
  },
  focus(): void {
    input.value?.focus()
  },
})
</script>

<template>
  <div class="current-key">
    <label class="current-key__label" :for="id">{{ label }}</label>
    <div class="current-key__row">
      <input
        :id="id"
        ref="input"
        class="current-key__input"
        :type="shown ? 'text' : 'password'"
        autocomplete="current-password"
        spellcheck="false"
        :readonly="readonly"
        :aria-invalid="error ? 'true' : undefined"
        :aria-describedby="error ? `${id}-error` : undefined"
        @input="filled = (input?.value ?? '') !== ''"
      />
      <OIconButton
        :label="shown ? t('protection.passphrase.hide') : t('protection.passphrase.show')"
        :icon="shown ? EyeOff : Eye"
        :aria-pressed="shown ? 'true' : 'false'"
        @click="shown = !shown"
      />
    </div>
    <div aria-live="polite">
      <OFieldError v-if="error" :id="`${id}-error`" silent>{{ error }}</OFieldError>
    </div>
  </div>
</template>

<style scoped>
.current-key {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-2);
}
.current-key__label {
  font-weight: var(--o-weight-semibold);
}
.current-key__row {
  display: flex;
  gap: var(--o-space-2);
  align-items: center;
}
.current-key__input {
  box-sizing: border-box;
  flex: 1;
  block-size: var(--o-control-height);
  padding-inline: var(--o-control-padding-x);
  border: 1px solid var(--o-color-border-strong);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface);
  color: var(--o-color-text);
  font: inherit;
  font-size: var(--o-text-body);
}
.current-key__input[aria-invalid='true'] {
  border-color: var(--o-color-danger);
}
</style>
