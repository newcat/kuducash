<script setup lang="ts">
import { computed, ref, shallowRef, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import type { KeyInput } from '@/api/generated/types'
import OButton from '@/design-system/components/OButton.vue'
import OConfirmDialog from '@/design-system/components/OConfirmDialog.vue'
import ODialog from '@/design-system/components/ODialog.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import { useToast } from '@/design-system/components/toast'
import { useConnectionStore } from '@/stores/connection'
import { useShellStore } from '@/stores/shell'
import { toKeyInput } from './current-key'
import CurrentKeyField from './CurrentKeyField.vue'
import { openDialog, refreshDeviceStatus, setEncrypted } from './dialogs'
import { useProtectionError } from './errors'
import { runRewrite, type Rewrite } from './rewrite'
import RewritePending from './RewritePending.vue'

/** Remove protection (FEAT-BOOK-ENCRYPTION 8, desktop): verify, confirm, rewrite. */
const { t } = useI18n()
const client = useClient()
const shell = useShellStore()
const connection = useConnectionStore()
const toast = useToast()
const message = useProtectionError()

type Stage = 'form' | 'confirm' | 'working'
const stage = ref<Stage>('form')
const dialogOpen = computed({
  get: () => stage.value !== 'confirm',
  set: (v) => {
    if (!v && stage.value === 'form') close()
  },
})
const filled = ref(false)
const checking = ref(false)
const currentError = ref<string | null>(null)
const error = ref<string | null>(null)
const rewrite = shallowRef<Rewrite<unknown> | null>(null)
let held: KeyInput | null = null

interface Field {
  value(): string
  clear(): void
  focus(): void
}
const current = useTemplateRef<Field>('current')

function close(): void {
  held = null
  openDialog.value = null
}

async function proceed(): Promise<void> {
  if (stage.value !== 'form' || checking.value) return
  if (!filled.value) {
    currentError.value = t('protection.current.empty')
    current.value?.focus()
    return
  }
  currentError.value = null
  error.value = null
  checking.value = true
  const key = await toKeyInput(current.value?.value() ?? '')
  current.value?.clear()
  try {
    await client.call('verify_key', { current: key })
    held = key
    stage.value = 'confirm'
  } catch (e) {
    currentError.value = message(e)
    current.value?.focus()
  } finally {
    checking.value = false
  }
}

async function confirm(): Promise<void> {
  const key = held
  held = null
  if (!key) return
  stage.value = 'working'
  const running = runRewrite(() => client.call('remove_protection', { current: key }), {
    client,
    connection,
  })
  rewrite.value = running
  try {
    await running.result
    setEncrypted(shell, false)
    await refreshDeviceStatus(client)
    close()
    toast.show({ text: t('protection.remove.done'), tone: 'success' })
  } catch (e) {
    error.value = message(e)
    stage.value = 'form'
  } finally {
    rewrite.value = null
  }
}
</script>

<template>
  <ODialog v-model:open="dialogOpen" :title="t('protection.remove.title')">
    <form v-if="stage === 'form'" class="dialog-form" novalidate @submit.prevent="proceed">
      <CurrentKeyField
        ref="current"
        v-model:filled="filled"
        :label="t('protection.current.passphrase_or_key')"
        :error="currentError"
        :readonly="checking"
      />
      <div aria-live="polite">
        <OInlineMessage v-if="error" tone="danger">{{ error }}</OInlineMessage>
      </div>
      <div class="dialog-form__actions">
        <OButton type="submit" variant="primary" :pending="checking">{{
          t('protection.continue')
        }}</OButton>
        <OButton variant="ghost" :disabled="checking" @click="close">{{
          t('protection.cancel')
        }}</OButton>
      </div>
    </form>
    <RewritePending
      v-else-if="stage === 'working'"
      :phase="rewrite?.phase.value ?? null"
      @cancel="rewrite?.cancel()"
    />
  </ODialog>
  <OConfirmDialog
    :open="stage === 'confirm'"
    :title="t('protection.remove.confirm_title')"
    :consequence="t('protection.remove.confirm_text')"
    :confirm-label="t('protection.remove.confirm')"
    @confirm="confirm"
    @cancel="close"
  />
</template>

<style scoped>
.dialog-form {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-4);
}
.dialog-form__hint {
  margin: 0;
  font-size: var(--o-text-sm);
  color: var(--o-color-text-muted);
}
.dialog-form__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--o-space-3);
}
</style>
