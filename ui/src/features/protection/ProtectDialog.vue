<script setup lang="ts">
import { computed, onMounted, ref, shallowRef, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import KButton from '@/design-system/components/KButton.vue'
import KCheckbox from '@/design-system/components/KCheckbox.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import { useToast } from '@/design-system/components/toast'
import { useConnectionStore } from '@/stores/connection'
import { useShellStore } from '@/stores/shell'
import { deviceStatus, openDialog, refreshDeviceStatus, setEncrypted } from './dialogs'
import { useProtectionError } from './errors'
import KPassphraseFields from './KPassphraseFields.vue'
import RecoveryKeyStep from './RecoveryKeyStep.vue'
import { runRewrite, type Rewrite } from './rewrite'
import RewritePending from './RewritePending.vue'

/** Protect an unprotected book (FEAT-BOOK-ENCRYPTION 3, desktop). */
const props = defineProps<{ bookName: string }>()
const { t } = useI18n()
const client = useClient()
const shell = useShellStore()
const connection = useConnectionStore()
const toast = useToast()
const message = useProtectionError()

type Stage = 'form' | 'working' | 'recovery'
const stage = ref<Stage>('form')
const open = computed({
  get: () => true,
  // Only the form can be dismissed; a rewrite and the recovery step finish first.
  set: (v) => {
    if (!v && stage.value === 'form') openDialog.value = null
  },
})
const valid = ref(false)
/** Waiting for the strength estimate before protecting. */
const checking = ref(false)
const remember = ref(false)
const backups = ref(0)
const deleteBackups = ref(true)
const error = ref<string | null>(null)
const rewrite = shallowRef<Rewrite<unknown> | null>(null)
const recoveryKey = ref<string | null>(null)

interface PassphraseFields {
  ready(): Promise<boolean>
  value(): string
  clear(): void
  showErrors(): void
  focus(): void
}
const fields = useTemplateRef<PassphraseFields>('fields')
const keychain = computed(() => deviceStatus.value?.keychain_available ?? false)

async function protect(): Promise<void> {
  if (stage.value !== 'form' || checking.value) return
  checking.value = true
  const ok = (await fields.value?.ready()) ?? false
  checking.value = false
  if (!ok) {
    fields.value?.showErrors()
    fields.value?.focus()
    return
  }
  const passphrase = fields.value?.value() ?? ''
  fields.value?.clear()
  error.value = null
  stage.value = 'working'
  const running = runRewrite(
    () =>
      client.call('protect_book', {
        passphrase,
        delete_backups: backups.value > 0 && deleteBackups.value,
      }),
    { client, connection },
  )
  rewrite.value = running
  try {
    const done = await running.result
    setEncrypted(shell, true)
    if (remember.value && keychain.value) {
      try {
        await client.call('remember_device', { on: true })
      } catch (e) {
        toast.show({ text: message(e), tone: 'danger' })
      }
    }
    await refreshDeviceStatus(client)
    recoveryKey.value = done.recovery_key
    stage.value = done.recovery_key ? 'recovery' : 'form'
    if (!done.recovery_key) finish()
  } catch (e) {
    error.value = message(e)
    stage.value = 'form'
  } finally {
    rewrite.value = null
  }
}

function finish(): void {
  recoveryKey.value = null
  openDialog.value = null
  toast.show({ text: t('protection.protect.done'), tone: 'success' })
}

onMounted(async () => {
  try {
    backups.value = (await client.call('unprotected_backups', {}, { background: true })).count
  } catch {
    backups.value = 0
  }
})
</script>

<template>
  <KDialog
    v-model:open="open"
    :title="stage === 'recovery' ? t('protection.step.title') : t('protection.protect.title')"
  >
    <form v-if="stage === 'form'" class="dialog-form" novalidate @submit.prevent="protect">
      <KPassphraseFields
        ref="fields"
        v-model:valid="valid"
        :book-name="props.bookName"
        :file-name="`${props.bookName}.kuducash`"
      />
      <KCheckbox v-model="remember" :label="t('unlock.remember')" :disabled="!keychain" />
      <p v-if="!keychain" class="dialog-form__hint">{{ t('unlock.no_keychain') }}</p>
      <template v-if="backups > 0">
        <KCheckbox
          v-model="deleteBackups"
          :label="t('protection.protect.delete_backups', { n: String(backups) }, backups)"
        />
        <p class="dialog-form__hint">{{ t('protection.protect.delete_backups_hint') }}</p>
      </template>
      <p class="dialog-form__hint">{{ t('protection.protect.explanation') }}</p>
      <div aria-live="polite">
        <KInlineMessage v-if="error" tone="danger">{{ error }}</KInlineMessage>
      </div>
      <div class="dialog-form__actions">
        <KButton type="submit" variant="primary" :pending="checking">{{
          t('protection.protect.submit')
        }}</KButton>
        <KButton variant="ghost" @click="openDialog = null">{{ t('protection.cancel') }}</KButton>
      </div>
    </form>
    <RewritePending
      v-else-if="stage === 'working'"
      :phase="rewrite?.phase.value ?? null"
      @cancel="rewrite?.cancel()"
    />
    <RecoveryKeyStep
      v-else-if="recoveryKey"
      :recovery-key="recoveryKey"
      :book-name="props.bookName"
      hide-title
      @done="finish"
      @skipped="finish"
    />
  </KDialog>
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
