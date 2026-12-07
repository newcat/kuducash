<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import { useAllAccounts } from '@/api/queries'
import OButton from '@/design-system/components/OButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OSkeleton from '@/design-system/components/OSkeleton.vue'
import NotFoundView from '@/shell/NotFoundView.vue'
import ViewHeader from '@/shell/ViewHeader.vue'

/** An account: its header in M5; FEAT-REGISTER brings the register (plan decision 13). */
const { t } = useI18n()
const route = useRoute()
const accounts = useAllAccounts()
const byId = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
const account = computed(() => byId.value.get(String(route.params.accountId)) ?? null)
const parentPath = computed(() => {
  const names: string[] = []
  for (let p = account.value?.parent ?? null; p !== null;) {
    const parent = byId.value.get(p)
    if (!parent) break
    names.unshift(parent.name)
    p = parent.parent
  }
  return names.join(' › ')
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
  <ViewHeader v-else-if="account" :title="account.name" v-bind="parentPath ? { parentPath } : {}" />
  <NotFoundView v-else />
</template>
