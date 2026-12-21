<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import KConfirmDialog from '@/design-system/components/KConfirmDialog.vue'
import { draftName } from '@/features/price-providers/editor'
import { useDraftsStore } from '@/stores/drafts'
import { discardRequest } from './session'

/** "Discard your unfinished transaction…?" before a lock or window close (UX-APP-SHELL 4.7). */
const { t } = useI18n()
const drafts = useDraftsStore()
const router = useRouter()

/** The name of the provider a draft belongs to; null for any other draft (FEAT-PRICE-PROVIDERS 3.3). */
const providerName = (d: { route: string; data: unknown }) => draftName(d.route, d.data)
const onlyProvider = computed(() => {
  const first = drafts.first
  return drafts.count === 1 && first !== undefined && providerName(first) !== null
})

const title = computed(() => {
  if (drafts.count > 1) {
    const mixed = Object.values(drafts.byRoute).some((d) => providerName(d) !== null)
    return t(mixed ? 'drafts.confirm.many_mixed' : 'drafts.confirm.many', {
      count: String(drafts.count),
    })
  }
  const first = drafts.first
  const provider = first === undefined ? null : providerName(first)
  if (provider !== null) {
    return provider === ''
      ? t('drafts.confirm.provider_unnamed')
      : t('drafts.confirm.provider', { name: provider })
  }
  const name = drafts.first?.accountName
  return name ? t('drafts.confirm.one', { account: name }) : t('drafts.confirm.unnamed')
})

function discard() {
  discardRequest.value?.answer(true)
}
function goToDraft() {
  const route = drafts.first?.route
  discardRequest.value?.answer(false)
  if (route) void router.push(route)
}
</script>

<template>
  <KConfirmDialog
    :open="discardRequest !== null"
    :title="title"
    :consequence="
      t(onlyProvider ? 'drafts.confirm.consequence_provider' : 'drafts.confirm.consequence')
    "
    :confirm-label="t('drafts.confirm.discard')"
    :cancel-label="t('drafts.confirm.go_to')"
    @confirm="discard"
    @cancel="goToDraft"
  />
</template>
