<script setup lang="ts">
import { computed, onBeforeUnmount, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import type { CommodityDto, CreatedSecurityDto } from '@/api/generated/types'
import { useAllCommodities } from '@/api/queries'
import { useToast } from '@/design-system/components/toast'
import { useSecurityActions } from './actions'
import DeleteSecurityDialog from './DeleteSecurityDialog.vue'
import { useSecurityDialogs } from './dialog'
import SecurityDialog from './SecurityDialog.vue'

/**
 * Renders the open security dialog (FEAT-COMMODITIES 2 and 4), and says where a new security
 * leads. Lives in the open-book layout, so it works from anywhere in an open book.
 */
const dialogs = useSecurityDialogs()
const router = useRouter()
const toast = useToast()
const { t } = useI18n()
const actions = useSecurityActions()
const commodities = useAllCommodities()

/** The security with this id; never a currency, which has no dialogs. */
const security = (id: string): CommodityDto | null =>
  commodities.data.value?.find((c) => c.id === id && !c.is_currency) ?? null

const editing = computed(() => (dialogs.open?.kind === 'edit' ? security(dialogs.open.id) : null))
// Kept while the dialog is open: deleting takes the security out of the list before the
// dialog is done, and an Undo would otherwise bring the request back to life.
const deleting = shallowRef<CommodityDto | null>(null)
watch(
  [() => dialogs.open, () => commodities.data.value],
  () => {
    const open = dialogs.open
    if (open?.kind !== 'delete') deleting.value = null
    else if (deleting.value?.id !== open.id) deleting.value = security(open.id)
  },
  { immediate: true },
)
// A request doesn't outlive the open book.
onBeforeUnmount(() => {
  dialogs.close()
})

async function created(result: CreatedSecurityDto): Promise<void> {
  const { security, account } = result
  dialogs.close()
  await router.push(`/prices/${security.id}`)
  toast.show({
    text: t('securities.toast.added', { name: security.name }),
    ...(account
      ? {
          action: {
            label: t('securities.toast.open_account'),
            run: async () => {
              await router.push(`/accounts/${account.id}`)
            },
          },
        }
      : {}),
  })
}
</script>

<template>
  <SecurityDialog
    v-if="dialogs.open?.kind === 'add'"
    with-account
    @created="created"
    @close="dialogs.close()"
  />
  <SecurityDialog
    v-else-if="editing"
    :key="editing.id"
    :security="editing"
    :with-account="false"
    @saved="dialogs.close()"
    @close="dialogs.close()"
  />
  <DeleteSecurityDialog
    v-else-if="deleting"
    :key="deleting.id"
    :security="deleting"
    :actions="actions"
    @close="dialogs.close()"
  />
</template>
