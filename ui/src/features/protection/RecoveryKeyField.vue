<script setup lang="ts">
import { computed, ref, useId, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import KFieldError from '@/design-system/components/KFieldError.vue'
import { checkRecoveryKey, formatRecoveryKeyInput, type RecoveryKeyCheck } from './recovery-key'

/**
 * A recovery key as the user types or pastes it (NFR-SECURITY 2.2, FEAT-UNLOCK 3): grouped
 * while typing, checked before anything is sent. The key lives only in the input.
 */
const { label, readonly } = defineProps<{ label?: string; readonly?: boolean }>()
const valid = defineModel<boolean>('valid', { default: false })
const emit = defineEmits<{ submit: [] }>()
const { t } = useI18n()
const input = useTemplateRef<HTMLInputElement>('input')
const id = useId()
const errorId = `${id}-error`

const check = ref<RecoveryKeyCheck>({ complete: false, valid: false, typoGroup: null })
let version = 0

async function onInput(): Promise<void> {
  const el = input.value
  if (!el) return
  const { text, caret } = formatRecoveryKeyInput(el.value, el.selectionStart ?? el.value.length)
  if (text !== el.value) {
    el.value = text
    el.setSelectionRange(caret, caret)
  }
  const mine = ++version
  const result = await checkRecoveryKey(text)
  if (mine === version) check.value = result
}

watch(
  () => check.value.valid,
  (v) => {
    valid.value = v
  },
  { immediate: true },
)

const error = computed(() => {
  if (check.value.typoGroup !== null)
    return t('protection.recovery_key.typo_group', { group: String(check.value.typoGroup) })
  return check.value.complete && !check.value.valid ? t('protection.recovery_key.typo') : null
})

defineExpose({
  value: (): string => input.value?.value ?? '',
  clear(): void {
    if (input.value) input.value.value = ''
    version++
    check.value = { complete: false, valid: false, typoGroup: null }
  },
  focus(): void {
    input.value?.focus()
  },
})
</script>

<template>
  <div class="recovery-field">
    <label class="recovery-field__label" :for="id">{{
      label ?? t('protection.recovery_key.label')
    }}</label>
    <input
      :id="id"
      ref="input"
      class="recovery-field__input"
      type="text"
      autocomplete="off"
      autocapitalize="characters"
      spellcheck="false"
      :readonly="readonly"
      :aria-invalid="error ? 'true' : undefined"
      :aria-describedby="error ? errorId : undefined"
      @input="onInput"
      @keydown.enter.prevent="emit('submit')"
    />
    <div aria-live="polite">
      <KFieldError v-if="error" :id="errorId" silent>{{ error }}</KFieldError>
    </div>
  </div>
</template>

<style scoped>
.recovery-field {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-2);
}
.recovery-field__label {
  font-size: var(--k-text-body);
  line-height: var(--k-text-body-lh);
  font-weight: var(--k-weight-semibold);
}
.recovery-field__input {
  box-sizing: border-box;
  block-size: var(--k-control-height);
  padding-inline: var(--k-control-padding-x);
  border: 1px solid var(--k-color-border-strong);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface);
  color: var(--k-color-text);
  font-family: var(--k-font-mono);
  font-size: var(--k-text-body);
}
.recovery-field__input[aria-invalid='true'] {
  border-color: var(--k-color-danger);
}
</style>
