<script setup lang="ts">
import { computed, onBeforeUnmount } from 'vue'
import { useRoute } from 'vue-router'
import { useAllAccounts, useBookOverview } from '@/api/queries'
import { useCommandRegistry } from '@/commands/registry'
import { usePrefsStore } from '@/stores/prefs'
import AccountDialog from './AccountDialog.vue'
import DeleteAccountDialog from './DeleteAccountDialog.vue'
import MoveDialog from './MoveDialog.vue'
import { useAccountOps } from './ops'
import { accountCommands } from './commands'
import { useAccountDialogs } from './dialogs'

/**
 * Renders the open account dialog and registers the account commands (FEAT-ACCOUNTS 8).
 * Lives in the open-book layout, so commands exist only with an open book.
 */
const dialogs = useAccountDialogs()
const prefs = usePrefsStore()
const route = useRoute()
const accounts = useAllAccounts()
const overview = useBookOverview()
const byId = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
const defaultCurrency = computed(() => overview.data.value?.settings.default_currency ?? '')

/** The account the commands act on: the open account's view. */
const current = () => {
  const id = route.params.accountId
  return typeof id === 'string' ? (byId.value.get(id) ?? null) : null
}

const ops = useAccountOps()
const actions = ops.actions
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
    :name="dialogs.open.name ?? ''"
    v-bind="dialogs.open.security ? { security: dialogs.open.security } : {}"
    :return-to="dialogs.open.returnTo ?? null"
    :default-currency="defaultCurrency"
    :actions="actions"
    @created="(id) => dialogs.settleForEntry(id)"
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
  <MoveDialog
    v-else-if="dialogs.open?.kind === 'move' && byId.has(dialogs.open.id)"
    :key="`move-${dialogs.open.id}`"
    :account-id="dialogs.open.id"
    :actions="actions"
    @close="dialogs.close()"
  />
  <DeleteAccountDialog
    v-else-if="dialogs.open?.kind === 'delete' && byId.has(dialogs.open.id)"
    :key="`delete-${dialogs.open.id}`"
    :account-id="dialogs.open.id"
    :merge="dialogs.open.merge"
    :actions="actions"
    @close="dialogs.close()"
  />
</template>
