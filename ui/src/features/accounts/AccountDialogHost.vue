<script setup lang="ts">
import { computed, onBeforeUnmount } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useAllAccounts, useBookOverview } from '@/api/queries'
import { useCommandRegistry } from '@/commands/registry'
import { usePrefsStore } from '@/stores/prefs'
import AccountDialog from './AccountDialog.vue'
import { useAccountActions } from './actions'
import { accountCommands, type AccountOps } from './commands'
import { useAccountDialogs } from './dialogs'

/**
 * Renders the open account dialog and registers the account commands (FEAT-ACCOUNTS 8).
 * Lives in the open-book layout, so commands exist only with an open book.
 */
const dialogs = useAccountDialogs()
const actions = useAccountActions()
const prefs = usePrefsStore()
const route = useRoute()
const router = useRouter()
const accounts = useAllAccounts()
const overview = useBookOverview()
const byId = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
const defaultCurrency = computed(() => overview.data.value?.settings.default_currency ?? '')

/** The account the commands act on: the open account's view. */
const current = () => {
  const id = route.params.accountId
  return typeof id === 'string' ? (byId.value.get(id) ?? null) : null
}

const ops: AccountOps = {
  open: (id) => void router.push(`/accounts/${id}`),
  add: (o) => {
    dialogs.openAdd(o)
  },
  edit: (id) => {
    dialogs.openEdit(id)
  },
  rename: (id) => {
    dialogs.startRename(id)
  },
  move: (id) => {
    dialogs.openMove(id)
  },
  merge: (id) => {
    dialogs.openDelete(id, { merge: true })
  },
  setHidden: (id, hidden) => {
    void actions.setHidden(id, hidden)
  },
  remove: (id) => {
    dialogs.openDelete(id)
  },
  toggleShowHidden: () => {
    prefs.set('showHidden', !prefs.prefs.showHidden)
  },
  startingBalances: () => void router.push('/settings/book#starting-balances'),
}
const unregister = useCommandRegistry().register(
  accountCommands(current, ops, () => prefs.prefs.showHidden),
)
onBeforeUnmount(unregister)
</script>

<template>
  <AccountDialog
    v-if="dialogs.open?.kind === 'add' && defaultCurrency"
    :key="JSON.stringify(dialogs.open)"
    mode="create"
    :parent-id="dialogs.open.parent"
    :category="dialogs.open.category"
    :default-currency="defaultCurrency"
    :actions="actions"
    @close="dialogs.close()"
  />
  <AccountDialog
    v-else-if="dialogs.open?.kind === 'edit' && byId.has(dialogs.open.id)"
    :key="dialogs.open.id"
    mode="edit"
    :account-id="dialogs.open.id"
    :default-currency="defaultCurrency"
    :actions="actions"
    @close="dialogs.close()"
  />
</template>
