<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import KButton from '@/design-system/components/KButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KPending from '@/design-system/components/KPending.vue'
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
  <KInlineMessage v-if="!connection.online" tone="warning" class="banners__connection">
    <span class="banners__row">
      <KPending />
      <span>{{ t('banner.connection_lost') }}</span>
      <KButton variant="ghost" @click="connection.retryNow()">{{ t('banner.try_now') }}</KButton>
    </span>
  </KInlineMessage>
  <KInlineMessage
    v-if="open?.recoveryUnlock"
    tone="info"
    dismissible
    class="banners__connection"
    @dismiss="dismiss('recoveryUnlock')"
  >
    {{ t('banner.recovery_unlock') }}
    <template #action>
      <KButton @click="changePassphrase">{{ t('banner.change_passphrase') }}</KButton>
    </template>
  </KInlineMessage>
  <KInlineMessage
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
  </KInlineMessage>
</template>

<style scoped>
.banners__connection {
  margin-inline: var(--k-space-6);
  margin-block-end: var(--k-space-4);
}
.banners__row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--k-space-3);
}
</style>
