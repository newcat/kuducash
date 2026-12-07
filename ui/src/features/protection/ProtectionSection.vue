<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import OButton from '@/design-system/components/OButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OSwitch from '@/design-system/components/OSwitch.vue'
import { useToast } from '@/design-system/components/toast'
import { usePlatform } from '@/platform/platform'
import { useShellStore } from '@/stores/shell'
import ChangePassphraseDialog from './ChangePassphraseDialog.vue'
import { deviceStatus, openDialog, refreshDeviceStatus } from './dialogs'
import { useProtectionError } from './errors'
import ProtectDialog from './ProtectDialog.vue'
import RemoveProtectionDialog from './RemoveProtectionDialog.vue'
import ShowRecoveryKeyDialog from './ShowRecoveryKeyDialog.vue'

/** Settings → Book → Protection (FEAT-BOOK-ENCRYPTION 1). */
const { t } = useI18n()
const client = useClient()
const platform = usePlatform()
const shell = useShellStore()
const toast = useToast()
const message = useProtectionError()
const desktop = platform.mode === 'desktop'

const book = computed(() => (shell.state.kind === 'open' ? shell.state.book : null))
const encrypted = computed(() => book.value?.encrypted ?? true)
const switching = ref(false)

/** FEAT-BOOK-ENCRYPTION 9: no passphrase asked, and no history entry. */
const remembered = computed<boolean>({
  get: () => deviceStatus.value?.remembered ?? false,
  set: (on) => {
    void setRemembered(on)
  },
})
async function setRemembered(on: boolean): Promise<void> {
  if (switching.value) return
  switching.value = true
  try {
    await client.call('remember_device', { on })
  } catch (e) {
    toast.show({ text: message(e), tone: 'danger' })
  } finally {
    await refreshDeviceStatus(client)
    switching.value = false
  }
}

onMounted(() => {
  if (desktop) void refreshDeviceStatus(client)
})
</script>

<template>
  <section class="protection" :aria-labelledby="'protection-title'">
    <h2 id="protection-title" class="protection__title">{{ t('protection.section.title') }}</h2>
    <template v-if="!encrypted && desktop">
      <OInlineMessage tone="warning">{{ t('protection.section.unprotected') }}</OInlineMessage>
      <div class="protection__actions">
        <OButton @click="openDialog = 'protect'">{{ t('command.book.protect') }}</OButton>
      </div>
    </template>
    <template v-else>
      <p class="protection__status">{{ t('protection.section.protected') }}</p>
      <div class="protection__actions">
        <OButton @click="openDialog = 'change'">{{ t('command.book.change_passphrase') }}</OButton>
        <OButton @click="openDialog = 'show'">{{ t('command.book.show_recovery_key') }}</OButton>
        <OButton v-if="desktop" @click="openDialog = 'remove'">{{
          t('command.book.remove_protection')
        }}</OButton>
      </div>
      <template v-if="desktop">
        <OSwitch
          v-model="remembered"
          :label="t('unlock.remember')"
          :description="t('protection.section.remember_description')"
          :disabled="switching || !(deviceStatus?.keychain_available ?? false)"
        />
        <p v-if="deviceStatus && !deviceStatus.keychain_available" class="protection__hint">
          {{ t('unlock.no_keychain') }}
        </p>
      </template>
    </template>
    <template v-if="book">
      <ProtectDialog v-if="openDialog === 'protect' && desktop" :book-name="book.name" />
      <ChangePassphraseDialog v-else-if="openDialog === 'change'" :book-name="book.name" />
      <ShowRecoveryKeyDialog v-else-if="openDialog === 'show'" :book-name="book.name" />
      <RemoveProtectionDialog v-else-if="openDialog === 'remove' && desktop" />
    </template>
  </section>
</template>

<style scoped>
.protection {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-4);
}
.protection__title {
  margin: 0;
  font-size: var(--o-text-lg);
}
.protection__status,
.protection__hint {
  margin: 0;
}
.protection__hint {
  font-size: var(--o-text-sm);
  color: var(--o-color-text-muted);
}
.protection__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--o-space-3);
}
</style>
