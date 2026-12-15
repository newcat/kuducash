<script setup lang="ts">
import { useQuery } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import { presentError } from '@/api/present'
import { useAllAccounts } from '@/api/queries'
import KButton from '@/design-system/components/KButton.vue'
import KCombobox from '@/design-system/components/KCombobox.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KField from '@/design-system/components/KField.vue'
import { buildTree, flattenVisible } from '@/shell/tree'
import { usePrefsStore } from '@/stores/prefs'
import type { AccountActions } from './actions'

/** Move to… (FEAT-ACCOUNTS 5.2): the keyboard and screen-reader way to move an account. */
const props = defineProps<{ accountId: string; actions: AccountActions }>()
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

// Only valid parents, as the core lists them (plan decision 6).
const targets = useQuery({
  queryKey: ['account_targets', props.accountId, 'parent'] as const,
  queryFn: () => client.call('account_targets', { id: props.accountId, purpose: 'parent' }),
})
const TOP = '__top'
const options = computed(() => {
  const allowed = new Set(targets.data.value ?? [])
  const tree = buildTree(accounts.data.value ?? [], {
    expert: true,
    showHidden: false,
    language: prefs.language,
  })
  const nodes = flattenVisible(tree, new Set(tree.byId.keys())).filter((n) => allowed.has(n.id))
  return [
    { value: TOP, label: t('accounts.dialog.top_level') },
    ...nodes.map((n) => ({ value: n.id, label: n.name, depth: n.depth + 1 })),
  ]
})
const target = ref<string | null>(account.value?.parent ?? TOP)
const error = ref<string | null>(null)
const pending = ref(false)

async function submit(): Promise<void> {
  const a = account.value
  if (pending.value || !a || target.value === null) return
  error.value = null
  const parent = target.value === TOP ? null : (byId.value.get(target.value) ?? null)
  pending.value = true
  try {
    await props.actions.move(a.id, parent ? { id: parent.id, name: parent.name } : null)
    emit('close')
  } catch (e) {
    const err = KuduCashError.from(e)
    // §5.3: the collision names the target.
    error.value =
      err.code === 'account.duplicate_name'
        ? parent
          ? t('accounts.move.taken_inside', { name: a.name, parent: parent.name })
          : t('accounts.move.taken_top', { name: a.name })
        : presentError(
            err,
            (k, p) => t(k, p ?? {}),
            (k) => i18n.te(k),
          ).message
  } finally {
    pending.value = false
  }
}
</script>

<template>
  <KDialog v-model:open="open" :title="t('accounts.move.title', { name: account?.name ?? '' })">
    <form class="move-dialog" novalidate @submit.prevent="submit">
      <KField :label="t('accounts.dialog.inside')" v-bind="error ? { error } : {}">
        <KCombobox v-model="target" :options="options" :label="t('accounts.dialog.inside')" />
      </KField>
      <footer class="move-dialog__footer">
        <KButton @click="emit('close')">{{ t('accounts.dialog.cancel') }}</KButton>
        <KButton variant="primary" type="submit" :pending="pending">
          {{ t('accounts.move.submit') }}
        </KButton>
      </footer>
    </form>
  </KDialog>
</template>

<style scoped>
.move-dialog {
  display: flex;
  flex-direction: column;
  gap: var(--k-gap-stack);
}
.move-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
}
</style>
