<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import OButton from '@/design-system/components/OButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OPending from '@/design-system/components/OPending.vue'
import { computed } from 'vue'
import { useRouter } from 'vue-router'
import { useCommandRegistry } from '@/commands/registry'
import { useFormat } from '@/i18n/context'
import { formatTimestamp } from '@/i18n/format/date'
import { useConnectionStore } from '@/stores/connection'
import { useShellStore } from '@/stores/shell'

/** Shell-wide notices below the view header (UX-APP-SHELL 11.2). */
const { t } = useI18n()
const connection = useConnectionStore()
const shell = useShellStore()
const registry = useCommandRegistry()
const router = useRouter()
const ctx = useFormat()

const open = computed(() => (shell.state.kind === 'open' ? shell.state : null))
/** Failed unlock attempts since the last unlock (FEAT-UNLOCK 6.6); not stored anywhere. */
const attempts = computed(() => open.value?.failedAttempts ?? null)

function dismiss(field: 'recoveryUnlock' | 'failedAttempts'): void {
  if (shell.state.kind === 'open')
    shell.state = { ...shell.state, [field]: field === 'recoveryUnlock' ? false : null }
}

/** FEAT-BOOK-ENCRYPTION 5, where the recovery key counts as the current passphrase. */
function changePassphrase(): void {
  const command = registry.byId('book.changePassphrase')
  if (command) void command.run()
  else void router.push('/settings/book')
}
</script>

<template>
  <OInlineMessage v-if="!connection.online" tone="warning" class="banners__connection">
    <span class="banners__row">
      <OPending />
      <span>{{ t('banner.connection_lost') }}</span>
      <OButton variant="ghost" @click="connection.retryNow()">{{ t('banner.try_now') }}</OButton>
    </span>
  </OInlineMessage>
  <OInlineMessage
    v-if="open?.recoveryUnlock"
    tone="info"
    dismissible
    class="banners__connection"
    @dismiss="dismiss('recoveryUnlock')"
  >
    {{ t('banner.recovery_unlock') }}
    <template #action>
      <OButton @click="changePassphrase">{{ t('banner.change_passphrase') }}</OButton>
    </template>
  </OInlineMessage>
  <OInlineMessage
    v-if="attempts"
    tone="warning"
    dismissible
    class="banners__connection"
    @dismiss="dismiss('failedAttempts')"
  >
    {{
      t(
        'banner.failed_attempts',
        {
          count: String(attempts.count),
          time: formatTimestamp(attempts.latest_at, ctx),
          address: attempts.latest_address,
        },
        attempts.count,
      )
    }}
  </OInlineMessage>
</template>

<style scoped>
.banners__connection {
  margin-inline: var(--o-space-6);
  margin-block-end: var(--o-space-4);
}
.banners__row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--o-space-3);
}
</style>
