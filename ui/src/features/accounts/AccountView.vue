<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import { useAllAccounts } from '@/api/queries'
import OButton from '@/design-system/components/OButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OSkeleton from '@/design-system/components/OSkeleton.vue'
import NotFoundView from '@/shell/NotFoundView.vue'
import ReconcileView from '@/features/reconcile/ReconcileView.vue'
import ImportStatementView from '@/features/import-bank/ImportStatementView.vue'
import RegisterView from '@/features/register/RegisterView.vue'

/**
 * An account's view: its register (FEAT-REGISTER 1.1), or its reconcile view (FEAT-RECONCILE
 * 4.1), once the accounts are loaded.
 */
const { t } = useI18n()
const route = useRoute()
const accounts = useAllAccounts()
const byId = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
const account = computed(() => byId.value.get(String(route.params.accountId)) ?? null)
const transactionId = computed(() => {
  const t = route.params.transactionId
  return typeof t === 'string' ? t : null
})
</script>

<template>
  <OSkeleton v-if="accounts.isPending.value" :rows="3" />
  <!-- A failed refetch keeps showing what was loaded (UX-APP-SHELL 11.2). -->
  <OInlineMessage v-else-if="accounts.isError.value && !accounts.data.value" tone="danger">
    {{ t('shell.tree.error') }}
    <template #action>
      <OButton @click="accounts.refetch()">{{ t('shell.fatal.retry') }}</OButton>
    </template>
  </OInlineMessage>
  <ReconcileView
    v-else-if="account && route.meta.view === 'reconcile'"
    :key="`reconcile-${account.id}`"
    :account="account"
  />
  <ImportStatementView
    v-else-if="account && route.meta.view === 'import'"
    :key="`import-${account.id}`"
    :account="account"
  />
  <RegisterView
    v-else-if="account"
    :key="account.id"
    :account="account"
    :transaction-id="transactionId"
  />
  <NotFoundView v-else />
</template>
