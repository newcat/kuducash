<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { RouterLink } from 'vue-router'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { CommodityDto, SecurityUsageDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import { localToday, useAllAccounts } from '@/api/queries'
import KButton from '@/design-system/components/KButton.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KSkeleton from '@/design-system/components/KSkeleton.vue'
import { parseCount } from '@/i18n/parse/count'
import { buildTree } from '@/shell/tree'
import { usePrefsStore } from '@/stores/prefs'
import type { SecurityActions } from './actions'

/**
 * Delete security… (FEAT-COMMODITIES 4.4). Deleting can be undone, so this is a `KDialog`,
 * not a confirmation of something irreversible. A security that nothing uses is deleted at
 * once, without showing anything.
 */
const props = defineProps<{ security: CommodityDto; actions: SecurityActions }>()
const emit = defineEmits<{ close: [] }>()
const i18n = useI18n()
const { t } = i18n
const client = useClient()
const prefs = usePrefsStore()
const accounts = useAllAccounts()
const usage = shallowRef<SecurityUsageDto | null>(null)
const error = ref<string | null>(null)
const pending = ref(false)
/** The number of prices changed, so the user is asked again, even about none. */
const askedAgain = ref(false)
/** Not while it deletes: a refusal would have nowhere to be shown. */
function close(): void {
  if (!pending.value) emit('close')
}
const open = computed({
  get: () => true,
  set: (v: boolean) => {
    if (!v) close()
  },
})
/** Closed or replaced while the usage loads: nothing may be deleted any more. */
let gone = false
onBeforeUnmount(() => {
  gone = true
})

const messageOf = (e: KuduCashError) =>
  presentError(
    e,
    (k, p) => t(k, p ?? {}),
    (k) => i18n.te(k),
  ).message

async function load(): Promise<void> {
  try {
    usage.value = await client.call('security_usage', {
      id: props.security.id,
      today: localToday(),
    })
  } catch (e) {
    error.value = messageOf(KuduCashError.from(e))
  }
}

async function remove(prices: number): Promise<void> {
  if (pending.value) return
  error.value = null
  pending.value = true
  try {
    await props.actions.remove(props.security, prices)
    emit('close')
  } catch (e) {
    const err = KuduCashError.from(e)
    if (err.code === 'security.price_count_changed') {
      // Nothing was deleted: ask again with the number there is now.
      usage.value = { accounts: [], prices: parseCount(err.params.count, 0) }
      askedAgain.value = true
      error.value = messageOf(err)
    } else if (err.code === 'app.commodity_in_use') {
      await load()
      if (!usage.value?.accounts.length) error.value = messageOf(err)
    } else error.value = messageOf(err)
  } finally {
    pending.value = false
  }
}

onMounted(async () => {
  await load()
  const found = usage.value
  if (!gone && found && found.accounts.length === 0 && found.prices === 0) await remove(0)
})

/** Whether every account that uses it is in the list of accounts. */
const complete = computed(() => {
  const known = new Set(accounts.data.value?.map((a) => a.id))
  return usage.value?.accounts.every((a) => known.has(a.account)) ?? true
})
// The list of accounts may be older than the usage: fetch it once more for one it lacks.
const fetchingAgain = ref(false)
let fetchedFor: SecurityUsageDto | null = null
watch([usage, () => accounts.isFetching.value], () => {
  if (!accounts.data.value || accounts.isFetching.value || complete.value) return
  if (fetchedFor === usage.value) return
  fetchedFor = usage.value
  fetchingAgain.value = true
  void accounts.refetch().finally(() => {
    fetchingAgain.value = false
  })
})

/** The accounts that use it, by full name, in sidebar order. */
const users = computed(() => {
  const ids = new Set(usage.value?.accounts.map((a) => a.account))
  if (ids.size === 0) return []
  const tree = buildTree(accounts.data.value ?? [], {
    expert: true,
    showHidden: true,
    language: prefs.language,
  })
  return [...tree.byId.values()]
    .filter((n) => ids.has(n.id))
    .map((n) => ({ id: n.id, name: n.path ? `${n.path} › ${n.name}` : n.name }))
})

const state = computed(() => {
  if (usage.value?.accounts.length) return 'blocked'
  if (usage.value && (usage.value.prices > 0 || askedAgain.value)) return 'confirm'
  return error.value === null ? null : 'failed'
})
const title = computed(() => {
  const count = usage.value?.prices ?? 0
  return state.value === 'confirm'
    ? t('securities.delete.confirm', { symbol: props.security.symbol, count }, count)
    : t('securities.delete.title')
})
const description = computed(() =>
  state.value === 'blocked'
    ? { description: t('securities.delete.blocked', { symbol: props.security.symbol }) }
    : {},
)
</script>

<template>
  <KDialog v-if="state" v-model:open="open" :title="title" v-bind="description">
    <template v-if="state === 'blocked'">
      <ul v-if="complete" class="delete-security__accounts">
        <li v-for="a in users" :key="a.id">
          <RouterLink :to="`/accounts/${a.id}`" @click="emit('close')">{{ a.name }}</RouterLink>
        </li>
      </ul>
      <KSkeleton
        v-else-if="accounts.isFetching.value || fetchingAgain"
        :rows="usage?.accounts.length ?? 1"
      />
      <KInlineMessage v-else tone="danger">
        {{ t('securities.accounts.load_error') }}
        <template #action>
          <KButton @click="accounts.refetch()">{{ t('shell.fatal.retry') }}</KButton>
        </template>
      </KInlineMessage>
    </template>
    <div aria-live="polite">
      <KInlineMessage v-if="error" tone="danger">{{ error }}</KInlineMessage>
    </div>
    <footer class="delete-security__footer">
      <template v-if="state === 'confirm'">
        <KButton @click="close">{{ t('accounts.dialog.cancel') }}</KButton>
        <KButton variant="primary" :pending="pending" @click="remove(usage?.prices ?? 0)">
          {{ t('securities.delete.submit') }}
        </KButton>
      </template>
      <KButton v-else @click="close">{{ t('securities.delete.close') }}</KButton>
    </footer>
  </KDialog>
</template>

<style scoped>
.delete-security__accounts {
  margin: 0;
  padding-inline-start: var(--k-space-5);
}
.delete-security__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
}
</style>
