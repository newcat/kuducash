<script setup lang="ts">
import { computed } from 'vue'
import { useRouter } from 'vue-router'
import { useAllAccounts } from '@/api/queries'
import { useReconcileDialog } from './dialog'
import StatementDialog from './StatementDialog.vue'

/**
 * Renders the statement dialog the store asks for (FEAT-RECONCILE 3). Continue opens the
 * reconcile view; Show changes opens the history of the changed reconciled transactions
 * (FEAT-HISTORY 6.1), after the dialog has closed (UX-APP-SHELL 3.7).
 */
const store = useReconcileDialog()
const router = useRouter()
const accounts = useAllAccounts()
const account = computed(
  () => (accounts.data.value ?? []).find((a) => a.id === store.account) ?? null,
)

function continued() {
  const id = store.account
  store.close()
  if (id === null) return
  const path = `/accounts/${id}/reconcile`
  if (router.currentRoute.value.path !== path) void router.push(path)
}
function showChanges(since: number) {
  const id = store.account
  store.close()
  if (id === null) return
  void router.push({ path: '/history', query: { account: id, reconciled_since: String(since) } })
}
</script>

<template>
  <StatementDialog
    v-if="account"
    :key="account.id"
    :account="account"
    @continued="continued"
    @show-changes="showChanges"
    @close="store.close()"
  />
</template>
