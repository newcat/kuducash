<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import OConfirmDialog from '@/design-system/components/OConfirmDialog.vue'
import { useDraftsStore } from '@/stores/drafts'
import { discardRequest } from './session'

/** "Discard your unfinished transaction…?" before a lock or window close (UX-APP-SHELL 4.7). */
const { t } = useI18n()
const drafts = useDraftsStore()
const router = useRouter()

const title = computed(() => {
  if (drafts.count > 1) return t('drafts.confirm.many', { count: String(drafts.count) })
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
  <OConfirmDialog
    :open="discardRequest !== null"
    :title="title"
    :consequence="t('drafts.confirm.consequence')"
    :confirm-label="t('drafts.confirm.discard')"
    :cancel-label="t('drafts.confirm.go_to')"
    @confirm="discard"
    @cancel="goToDraft"
  />
</template>
