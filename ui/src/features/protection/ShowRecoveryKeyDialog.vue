<script setup lang="ts">
import { computed, ref, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import OButton from '@/design-system/components/OButton.vue'
import ODialog from '@/design-system/components/ODialog.vue'
import CurrentKeyField from './CurrentKeyField.vue'
import { openDialog } from './dialogs'
import { useProtectionError } from './errors'
import RecoveryKeyStep from './RecoveryKeyStep.vue'

/** Show recovery key (FEAT-BOOK-ENCRYPTION 6): the current passphrase, never the key itself. */
const props = defineProps<{ bookName: string }>()
const { t } = useI18n()
const client = useClient()
const message = useProtectionError()

const filled = ref(false)
const pending = ref(false)
const error = ref<string | null>(null)
const recoveryKey = ref<string | null>(null)
const open = computed({
  get: () => true,
  set: (v) => {
    if (!v && recoveryKey.value === null) close()
  },
})

interface Field {
  value(): string
  clear(): void
  focus(): void
}
const current = useTemplateRef<Field>('current')

function close(): void {
  recoveryKey.value = null
  openDialog.value = null
}

async function show(): Promise<void> {
  if (pending.value) return
  if (!filled.value) {
    error.value = t('protection.current.empty')
    current.value?.focus()
    return
  }
  const passphrase = current.value?.value() ?? ''
  current.value?.clear()
  pending.value = true
  error.value = null
  try {
    recoveryKey.value = (await client.call('show_recovery_key', { passphrase })).recovery_key
  } catch (e) {
    error.value = message(e)
    current.value?.focus()
  } finally {
    pending.value = false
  }
}
</script>

<template>
  <ODialog
    v-model:open="open"
    :title="recoveryKey ? t('protection.step.title') : t('protection.show.title')"
    v-bind="recoveryKey ? { description: t('protection.show.current') } : {}"
  >
    <form v-if="!recoveryKey" class="dialog-form" novalidate @submit.prevent="show">
      <CurrentKeyField
        ref="current"
        v-model:filled="filled"
        :label="t('protection.current.passphrase')"
        :error="error"
        :readonly="pending"
      />
      <div class="dialog-form__actions">
        <OButton type="submit" variant="primary" :pending="pending">{{
          t('protection.show.submit')
        }}</OButton>
        <OButton variant="ghost" :disabled="pending" @click="close">{{
          t('protection.cancel')
        }}</OButton>
      </div>
    </form>
    <RecoveryKeyStep
      v-else
      :recovery-key="recoveryKey"
      :book-name="props.bookName"
      hide-title
      @done="close"
      @skipped="close"
    />
  </ODialog>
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
