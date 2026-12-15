<script setup lang="ts">
import { computed, ref, shallowRef, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import type { KeyInput } from '@/api/generated/types'
import KButton from '@/design-system/components/KButton.vue'
import KConfirmDialog from '@/design-system/components/KConfirmDialog.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import { useToast } from '@/design-system/components/toast'
import { useConnectionStore } from '@/stores/connection'
import { toKeyInput } from './current-key'
import CurrentKeyField from './CurrentKeyField.vue'
import { openDialog } from './dialogs'
import { useProtectionError } from './errors'
import KPassphraseFields from './KPassphraseFields.vue'
import RecoveryKeyStep from './RecoveryKeyStep.vue'
import { runRewrite, type Rewrite } from './rewrite'
import RewritePending from './RewritePending.vue'

/**
 * Change passphrase (FEAT-BOOK-ENCRYPTION 5): the current passphrase or recovery key and
 * a new passphrase, then the P5 confirmation, the rewrite and the new recovery key.
 */
const props = defineProps<{ bookName: string }>()
const { t } = useI18n()
const client = useClient()
const connection = useConnectionStore()
const toast = useToast()
const message = useProtectionError()

type Stage = 'form' | 'confirm' | 'working' | 'recovery'
const stage = ref<Stage>('form')
const dialogOpen = computed({
  get: () => stage.value !== 'confirm',
  set: (v) => {
    if (!v && stage.value === 'form') close()
  },
})
const currentFilled = ref(false)
const valid = ref(false)
const checking = ref(false)
const currentError = ref<string | null>(null)
const error = ref<string | null>(null)
const rewrite = shallowRef<Rewrite<unknown> | null>(null)
const recoveryKey = ref<string | null>(null)
// Between Continue and the confirmation the keys are held here only, never in a store,
// and dropped on Cancel (FEAT-BOOK-ENCRYPTION 5.3, NFR-SECURITY 7.2).
let held: { current: KeyInput; passphrase: string } | null = null

interface Field {
  value(): string
  clear(): void
  focus(): void
}
interface PassphraseFields extends Field {
  ready(): Promise<boolean>
  showErrors(): void
}
const current = useTemplateRef<Field>('current')
const fields = useTemplateRef<PassphraseFields>('fields')

function close(): void {
  held = null
  recoveryKey.value = null
  openDialog.value = null
}

async function proceed(): Promise<void> {
  if (stage.value !== 'form' || checking.value) return
  checking.value = true
  const ok = (await fields.value?.ready()) ?? false
  currentError.value = currentFilled.value ? null : t('protection.current.empty')
  if (!ok) fields.value?.showErrors()
  if (currentError.value || !ok) {
    checking.value = false
    if (currentError.value) current.value?.focus()
    else fields.value?.focus()
    return
  }
  error.value = null
  const key = await toKeyInput(current.value?.value() ?? '')
  try {
    await client.call('verify_key', { current: key })
  } catch (e) {
    // A wrong key: the new passphrase stays, the current one is typed again.
    current.value?.clear()
    currentError.value = message(e)
    checking.value = false
    current.value?.focus()
    return
  }
  held = { current: key, passphrase: fields.value?.value() ?? '' }
  current.value?.clear()
  fields.value?.clear()
  checking.value = false
  stage.value = 'confirm'
}

async function confirm(): Promise<void> {
  const keys = held
  held = null
  if (!keys) return
  stage.value = 'working'
  const running = runRewrite(
    () => client.call('change_passphrase', { current: keys.current, passphrase: keys.passphrase }),
    { client, connection },
  )
  rewrite.value = running
  try {
    const done = await running.result
    recoveryKey.value = done.recovery_key
    if (done.recovery_key) stage.value = 'recovery'
    else finish()
  } catch (e) {
    error.value = message(e)
    stage.value = 'form'
  } finally {
    rewrite.value = null
  }
}

function finish(): void {
  close()
  toast.show({ text: t('protection.change.done'), tone: 'success' })
}
</script>

<template>
  <KDialog
    v-model:open="dialogOpen"
    :title="stage === 'recovery' ? t('protection.step.title') : t('protection.change.title')"
  >
    <form v-if="stage === 'form'" class="dialog-form" novalidate @submit.prevent="proceed">
      <CurrentKeyField
        ref="current"
        v-model:filled="currentFilled"
        :label="t('protection.current.passphrase_or_key')"
        :error="currentError"
        :readonly="checking"
      />
      <KPassphraseFields
        ref="fields"
        v-model:valid="valid"
        :book-name="props.bookName"
        :file-name="`${props.bookName}.kuducash`"
      />
      <div aria-live="polite">
        <KInlineMessage v-if="error" tone="danger">{{ error }}</KInlineMessage>
      </div>
      <div class="dialog-form__actions">
        <KButton type="submit" variant="primary" :pending="checking">{{
          t('protection.continue')
        }}</KButton>
        <KButton variant="ghost" :disabled="checking" @click="close">{{
          t('protection.cancel')
        }}</KButton>
      </div>
    </form>
    <RewritePending
      v-else-if="stage === 'working'"
      :phase="rewrite?.phase.value ?? null"
      @cancel="rewrite?.cancel()"
    />
    <RecoveryKeyStep
      v-else-if="stage === 'recovery' && recoveryKey"
      :recovery-key="recoveryKey"
      :book-name="props.bookName"
      hide-title
      @done="finish"
      @skipped="finish"
    />
  </KDialog>
  <KConfirmDialog
    :open="stage === 'confirm'"
    :title="t('protection.change.confirm_title')"
    :consequence="t('protection.change.confirm_text')"
    :confirm-label="t('protection.change.confirm')"
    @confirm="confirm"
    @cancel="close"
  />
</template>

<style scoped>
.dialog-form {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-4);
}
.dialog-form__hint {
  margin: 0;
  font-size: var(--k-text-sm);
  color: var(--k-color-text-muted);
}
.dialog-form__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--k-space-3);
}
</style>
