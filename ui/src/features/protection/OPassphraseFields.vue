<script setup lang="ts">
import { Eye, EyeOff } from '@lucide/vue'
import { computed, onBeforeUnmount, ref, useId, useTemplateRef, watchEffect } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import type { StrengthDto } from '@/api/generated/types'
import OCheckbox from '@/design-system/components/OCheckbox.vue'
import OFieldError from '@/design-system/components/OFieldError.vue'
import OIconButton from '@/design-system/components/OIconButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'

/**
 * A new passphrase, typed twice, with the core's strength estimate (NFR-SECURITY 1,
 * FEAT-BOOK-ENCRYPTION). The passphrase lives only in the two inputs: the component keeps
 * flags about it, never the text (NFR-SECURITY 7.2).
 */
const props = defineProps<{ bookName: string; fileName: string }>()
const valid = defineModel<boolean>('valid', { default: false })
const i18n = useI18n()
const { t } = i18n
const client = useClient()

const first = useTemplateRef<HTMLInputElement>('first')
const second = useTemplateRef<HTMLInputElement>('second')
const id = useId()
const ids = {
  first: `${id}-first`,
  second: `${id}-second`,
  tip: `${id}-tip`,
  strength: `${id}-strength`,
  firstError: `${id}-first-error`,
  secondError: `${id}-second-error`,
}

const shown = ref(false)
const filled = ref(false)
const matches = ref(false)
const acknowledged = ref(false)
/** The estimate for the current text; `failed` asks for the acknowledgment to be safe. */
const strength = ref<StrengthDto | null>(null)
const estimating = ref(false)
const firstTouched = ref(false)
const secondTouched = ref(false)
const submitted = ref(false)

let version = 0
let timer: ReturnType<typeof setTimeout> | null = null
/** The estimate on its way, so a submit can wait for it (see `ready`). */
let inflight: Promise<void> = Promise.resolve()
const DEBOUNCE_MS = 150

function request(mine: number): Promise<void> {
  return client
    .call('estimate_passphrase', {
      passphrase: first.value?.value ?? '',
      book_name: props.bookName,
      file_name: props.fileName,
    })
    .then(
      (s) => s,
      // Without an estimate the passphrase is treated as weak (NFR-SECURITY 1.3).
      (): StrengthDto => ({ score: 0, weak: true, warning: null, suggestions: [] }),
    )
    .then((s) => {
      if (mine !== version) return
      strength.value = s
      estimating.value = false
    })
}

function estimate(): void {
  const mine = ++version
  if (timer) clearTimeout(timer)
  timer = null
  const text = first.value?.value ?? ''
  strength.value = null
  estimating.value = text !== ''
  if (text === '') {
    inflight = Promise.resolve()
    return
  }
  timer = setTimeout(() => {
    timer = null
    inflight = request(mine)
  }, DEBOUNCE_MS)
}

function compare(): void {
  const a = first.value?.value ?? ''
  const b = second.value?.value ?? ''
  filled.value = a !== ''
  matches.value = a === b
}

function onFirstInput(): void {
  acknowledged.value = false
  compare()
  estimate()
}

const weak = computed(() => strength.value?.weak === true)
const isValid = computed(
  () =>
    filled.value &&
    matches.value &&
    !estimating.value &&
    strength.value !== null &&
    (!weak.value || acknowledged.value),
)
watchEffect(() => {
  valid.value = isValid.value
})

const firstError = computed(() =>
  !filled.value && (firstTouched.value || submitted.value)
    ? t('protection.passphrase.empty')
    : null,
)
const secondError = computed(() =>
  filled.value && !matches.value && (secondTouched.value || submitted.value)
    ? t('protection.passphrase.mismatch')
    : null,
)
const ackError = computed(() =>
  submitted.value && weak.value && !acknowledged.value
    ? t('protection.passphrase.acknowledge_needed')
    : null,
)
const message = (key: string) => (i18n.te(key) ? t(key) : null)
const scoreLabel = computed(() =>
  strength.value ? t(`strength.score.${String(strength.value.score)}`) : null,
)

function describedBy(...parts: (string | null)[]): string {
  return parts.filter((p): p is string => p !== null).join(' ')
}

defineExpose({
  /**
   * Whether the fields are valid once the strength estimate for the current text is in. A
   * submit right after typing (or after a password manager filled the fields) waits for it
   * instead of being ignored.
   */
  async ready(): Promise<boolean> {
    if (timer) {
      clearTimeout(timer)
      timer = null
      inflight = request(version)
    }
    await inflight
    return isValid.value
  },
  /** The passphrase, read from the input when it's sent. */
  value: (): string => first.value?.value ?? '',
  /** Empties both fields, right after sending (NFR-SECURITY 7.2). */
  clear(): void {
    if (first.value) first.value.value = ''
    if (second.value) second.value.value = ''
    version++
    acknowledged.value = false
    firstTouched.value = false
    secondTouched.value = false
    submitted.value = false
    compare()
    strength.value = null
    estimating.value = false
  },
  /** Shows every error, as when the form is submitted. */
  showErrors(): void {
    submitted.value = true
  },
  focus(): void {
    first.value?.focus()
  },
})

onBeforeUnmount(() => {
  if (timer) clearTimeout(timer)
})
</script>

<template>
  <div class="passphrase">
    <div class="passphrase__field">
      <label class="passphrase__label" :for="ids.first">{{
        t('protection.passphrase.label')
      }}</label>
      <div class="passphrase__row">
        <input
          :id="ids.first"
          ref="first"
          class="passphrase__input"
          :type="shown ? 'text' : 'password'"
          autocomplete="new-password"
          spellcheck="false"
          :aria-invalid="firstError ? 'true' : undefined"
          :aria-describedby="describedBy(ids.tip, ids.strength, firstError ? ids.firstError : null)"
          @input="onFirstInput"
          @blur="firstTouched = filled || firstTouched"
        />
        <OIconButton
          :label="shown ? t('protection.passphrase.hide') : t('protection.passphrase.show')"
          :icon="shown ? EyeOff : Eye"
          :aria-pressed="shown ? 'true' : 'false'"
          @click="shown = !shown"
        />
      </div>
      <p :id="ids.tip" class="passphrase__hint">{{ t('protection.passphrase.tip') }}</p>
      <div :id="ids.strength" class="passphrase__strength" aria-live="polite">
        <template v-if="strength">
          <span class="passphrase__bar" aria-hidden="true">
            <span
              v-for="n in 4"
              :key="n"
              class="passphrase__segment"
              :class="{ 'passphrase__segment--on': n <= strength.score }"
            />
          </span>
          <span class="passphrase__score">
            <span class="o-visually-hidden">{{ t('strength.label') }}: </span>{{ scoreLabel }}
          </span>
          <span v-if="strength.warning && message(strength.warning)" class="passphrase__feedback">
            {{ message(strength.warning) }}
          </span>
          <span
            v-for="s in strength.suggestions.filter((k) => message(k))"
            :key="s"
            class="passphrase__feedback"
          >
            {{ message(s) }}
          </span>
        </template>
      </div>
      <OFieldError v-if="firstError" :id="ids.firstError">{{ firstError }}</OFieldError>
    </div>
    <div class="passphrase__field">
      <label class="passphrase__label" :for="ids.second">{{
        t('protection.passphrase.repeat')
      }}</label>
      <input
        :id="ids.second"
        ref="second"
        class="passphrase__input"
        :type="shown ? 'text' : 'password'"
        autocomplete="new-password"
        spellcheck="false"
        :aria-invalid="secondError ? 'true' : undefined"
        :aria-describedby="secondError ? ids.secondError : undefined"
        @input="compare"
        @blur="secondTouched = true"
      />
      <OFieldError v-if="secondError" :id="ids.secondError">{{ secondError }}</OFieldError>
    </div>
    <div v-if="weak && filled" class="passphrase__weak">
      <OInlineMessage tone="warning">{{ t('protection.passphrase.weak') }}</OInlineMessage>
      <OCheckbox v-model="acknowledged" :label="t('protection.passphrase.acknowledge')" />
      <OFieldError v-if="ackError">{{ ackError }}</OFieldError>
    </div>
  </div>
</template>

<style scoped>
.passphrase {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-5);
}
.passphrase__field {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-2);
}
.passphrase__label {
  font-size: var(--o-text-body);
  line-height: var(--o-text-body-lh);
  font-weight: var(--o-weight-semibold);
}
.passphrase__row {
  display: flex;
  gap: var(--o-space-2);
  align-items: center;
}
.passphrase__input {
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
.passphrase__input[aria-invalid='true'] {
  border-color: var(--o-color-danger);
}
.passphrase__hint,
.passphrase__strength {
  margin: 0;
  font-size: var(--o-text-sm);
  line-height: var(--o-text-sm-lh);
  color: var(--o-color-text-muted);
}
.passphrase__strength {
  display: flex;
  flex-wrap: wrap;
  gap: var(--o-space-2) var(--o-space-3);
  align-items: center;
}
.passphrase__bar {
  display: inline-flex;
  gap: var(--o-space-1);
}
.passphrase__segment {
  inline-size: var(--o-space-6);
  block-size: var(--o-space-1);
  border: 1px solid var(--o-color-border-strong);
  border-radius: var(--o-radius-sm);
}
.passphrase__segment--on {
  border-color: var(--o-color-accent);
  background: var(--o-color-accent);
}
.passphrase__score {
  color: var(--o-color-text);
  font-weight: var(--o-weight-semibold);
}
.passphrase__feedback {
  flex-basis: 100%;
}
.passphrase__weak {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-3);
}
@media (forced-colors: active) {
  .passphrase__segment--on {
    background: CanvasText;
  }
}
</style>
