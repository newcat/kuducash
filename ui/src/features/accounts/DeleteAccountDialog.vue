<script setup lang="ts">
import { useQuery } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { OcashError } from '@/api/errors'
import type { ParentChoiceDto, TargetPurposeDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import { localToday, useAllAccounts } from '@/api/queries'
import OButton from '@/design-system/components/OButton.vue'
import OCombobox from '@/design-system/components/OCombobox.vue'
import ODialog from '@/design-system/components/ODialog.vue'
import OField from '@/design-system/components/OField.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OSkeleton from '@/design-system/components/OSkeleton.vue'
import type { ComboOption } from '@/design-system/components/menu'
import { buildTree, flattenVisible } from '@/shell/tree'
import { usePrefsStore } from '@/stores/prefs'
import type { AccountActions } from './actions'

/**
 * Delete account… and Merge into… (FEAT-ACCOUNTS 7.2, 7.4): an undoable form, not a
 * confirmation (§7.3). It moves the transactions and sub-accounts, then deletes, as one command.
 */
const props = defineProps<{ accountId: string; merge: boolean; actions: AccountActions }>()
const emit = defineEmits<{ close: [] }>()
const i18n = useI18n()
const { t } = i18n
const client = useClient()
const prefs = usePrefsStore()
const accounts = useAllAccounts()
const byId = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
const account = computed(() => byId.value.get(props.accountId) ?? null)
const open = computed({
  get: () => true,
  set: (v: boolean) => {
    if (!v) emit('close')
  },
})

const usage = useQuery({
  queryKey: ['account_usage', props.accountId] as const,
  queryFn: () => client.call('account_usage', { id: props.accountId, today: localToday() }),
})
const transactions = computed(() => usage.data.value?.transactions ?? 0)
const children = computed(() => usage.data.value?.children ?? 0)
const targetsOf = (purpose: TargetPurposeDto, enabled: () => boolean) =>
  useQuery({
    queryKey: ['account_targets', props.accountId, purpose] as const,
    queryFn: () => client.call('account_targets', { id: props.accountId, purpose }),
    enabled: computed(enabled),
  })
const txTargets = targetsOf('transactions', () => transactions.value > 0)
const childTargets = targetsOf('children', () => children.value > 0)

/** The core's targets in tree order; plain mode leaves out opening-balance accounts (§7.5). */
function options(ids: readonly string[] | undefined): ComboOption<string>[] {
  const allowed = new Set(ids ?? [])
  const tree = buildTree(accounts.data.value ?? [], {
    expert: true,
    showHidden: false,
    language: prefs.language,
  })
  return flattenVisible(tree, new Set(tree.byId.keys()))
    .filter((n) => allowed.has(n.id) && (prefs.prefs.expert || n.kind !== 'opening_balance'))
    .map((n) => ({ value: n.id, label: n.name, depth: n.depth }))
}
const TOP = '__top'
const txOptions = computed(() => options(txTargets.data.value))
const childOptions = computed(() => [
  { value: TOP, label: t('accounts.dialog.top_level') },
  ...options(childTargets.data.value),
])
const txTo = ref<string | null>(null)
const childrenTo = ref<string | null>(null)

const ready = computed(
  () =>
    usage.data.value !== undefined &&
    (transactions.value === 0 || txTo.value !== null) &&
    (children.value === 0 || childrenTo.value !== null),
)
const pending = ref(false)
const error = ref<string | null>(null)
const childError = ref<string | null>(null)

async function submit(): Promise<void> {
  const a = account.value
  if (!a || !ready.value || pending.value) return
  error.value = null
  childError.value = null
  const choice: ParentChoiceDto | null =
    children.value === 0 || childrenTo.value === null
      ? null
      : childrenTo.value === TOP
        ? { kind: 'top_level' }
        : { kind: 'account', id: childrenTo.value }
  pending.value = true
  try {
    await props.actions.deleteMoving(a, transactions.value > 0 ? txTo.value : null, choice)
    emit('close')
  } catch (e) {
    const err = OcashError.from(e)
    const child =
      err.code === 'account.duplicate_name' ? byId.value.get(err.params.account ?? '') : undefined
    // Review Focus 2: the collision names the sub-account that can't move.
    if (child) childError.value = t('accounts.delete.child_taken', { name: child.name })
    else
      error.value = presentError(
        err,
        (k, p) => t(k, p ?? {}),
        (k) => i18n.te(k),
      ).message
  } finally {
    pending.value = false
  }
}

const title = computed(() =>
  t(props.merge ? 'accounts.delete.merge_title' : 'accounts.delete.title', {
    name: account.value?.name ?? '',
  }),
)
const txLabel = computed(() =>
  t('accounts.delete.transactions_to', { count: String(transactions.value) }, transactions.value),
)
const childLabel = computed(() =>
  t('accounts.delete.children_to', { count: String(children.value) }, children.value),
)
</script>

<template>
  <ODialog
    v-model:open="open"
    :title="title"
    v-bind="merge ? { description: t('accounts.delete.merge_explanation') } : {}"
  >
    <form class="delete-dialog" novalidate @submit.prevent="submit">
      <OSkeleton v-if="usage.isPending.value" :rows="2" />
      <template v-else>
        <OField v-if="transactions > 0" :label="txLabel">
          <OCombobox v-model="txTo" :options="txOptions" :label="txLabel" />
        </OField>
        <OField
          v-if="children > 0"
          :label="childLabel"
          v-bind="childError ? { error: childError } : {}"
        >
          <OCombobox v-model="childrenTo" :options="childOptions" :label="childLabel" />
        </OField>
      </template>
      <div aria-live="polite">
        <OInlineMessage v-if="error" tone="danger">{{ error }}</OInlineMessage>
      </div>
      <footer class="delete-dialog__footer">
        <OButton @click="emit('close')">{{ t('accounts.dialog.cancel') }}</OButton>
        <OButton variant="primary" type="submit" :pending="pending" :disabled="!ready">
          {{ t('accounts.delete.submit') }}
        </OButton>
      </footer>
    </form>
  </ODialog>
</template>

<style scoped>
.delete-dialog {
  display: flex;
  flex-direction: column;
  gap: var(--o-gap-stack);
}
.delete-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--o-space-3);
}
</style>
