<script setup lang="ts">
import { computed, toRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { CommodityDto } from '@/api/generated/types'
import { useAllAccounts } from '@/api/queries'
import KBadge from '@/design-system/components/KBadge.vue'
import KButton from '@/design-system/components/KButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KLink from '@/design-system/components/KLink.vue'
import KSkeleton from '@/design-system/components/KSkeleton.vue'
import { useAccountDialogs } from '@/features/accounts/dialogs'
import { useFormat } from '@/i18n/context'
import { commodityView } from '@/i18n/format/commodity'
import { formatMoney } from '@/i18n/format/money'
import { buildTree } from '@/shell/tree'
import { useConnectionStore } from '@/stores/connection'
import { usePrefsStore } from '@/stores/prefs'
import { usageRows } from './present'
import { useSecurityUsage } from './queries'

/** The accounts in a security, with their own balances, and a new one (FEAT-COMMODITIES 3.4). */
const props = defineProps<{ security: CommodityDto }>()
const { t } = useI18n()
const ctx = useFormat()
const prefs = usePrefsStore()
const connection = useConnectionStore()
const accountDialogs = useAccountDialogs()
const accounts = useAllAccounts()
const usage = useSecurityUsage(toRef(() => props.security.id))

const rows = computed(() => {
  const tree = buildTree(accounts.data.value ?? [], {
    expert: true,
    showHidden: true,
    language: prefs.language,
  })
  return usageRows(usage.data.value?.accounts ?? [], tree.byId, prefs.language)
})
const failed = computed(
  () =>
    (usage.isError.value && !usage.data.value) || (accounts.isError.value && !accounts.data.value),
)
const pending = computed(() => usage.isPending.value || accounts.isPending.value)
function retry(): void {
  void usage.refetch()
  void accounts.refetch()
}
const balanceText = (balance: string) =>
  formatMoney(balance, commodityView(props.security), ctx.value, { expert: prefs.prefs.expert })
</script>

<template>
  <section class="accounts" aria-labelledby="security-accounts-title">
    <h2 id="security-accounts-title" class="accounts__title">
      {{ t('securities.accounts.title') }}
    </h2>
    <KInlineMessage v-if="failed" tone="danger">
      {{ t('securities.accounts.load_error') }}
      <template #action>
        <KButton @click="retry">{{ t('shell.fatal.retry') }}</KButton>
      </template>
    </KInlineMessage>
    <KSkeleton v-else-if="pending" :rows="2" />
    <template v-else>
      <p v-if="rows.length === 0" class="accounts__text">
        {{ t('securities.accounts.empty') }}
      </p>
      <ul v-else class="accounts__list">
        <li v-for="row in rows" :key="row.id">
          <span class="accounts__name">
            <KLink :to="`/accounts/${row.id}`">{{ row.name }}</KLink>
            <KBadge v-if="row.hidden">{{ t('shell.tree.hidden') }}</KBadge>
          </span>
          <span class="accounts__balance">{{ balanceText(row.balance.amount) }}</span>
        </li>
      </ul>
      <div>
        <KButton
          :disabled="connection.readOnly"
          @click="accountDialogs.openAdd({ security: security.id })"
          >{{ t('securities.accounts.create') }}</KButton
        >
      </div>
    </template>
  </section>
</template>

<style scoped>
.accounts {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
  max-inline-size: calc(var(--k-space-9) * 9);
  margin-block-end: var(--k-space-5);
  padding: var(--k-space-4);
  border: 1px solid var(--k-color-border-subtle);
  border-radius: var(--k-radius-md);
}
.accounts__title {
  margin: 0;
  font-size: var(--k-text-lg);
}
.accounts__text {
  margin: 0;
}
.accounts__list {
  margin: 0;
  padding: 0;
  list-style: none;
}
.accounts__list li {
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
  gap: var(--k-space-1) var(--k-space-5);
}
.accounts__name {
  display: inline-flex;
  align-items: center;
  gap: var(--k-space-2);
  min-inline-size: 0;
  overflow-wrap: anywhere;
}
.accounts__balance {
  margin-inline-start: auto;
  font-variant-numeric: var(--k-font-numeric);
  white-space: nowrap;
}
</style>
