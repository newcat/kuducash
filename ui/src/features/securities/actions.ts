import { useQueryClient } from '@tanstack/vue-query'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { useClient } from '@/api'
import type { CommodityDto } from '@/api/generated/types'
import { useKuduCashMutation } from '@/api/queries'
import { useUndoRedo } from '@/commands/undo'
import { useToast } from '@/design-system/components/toast'

/** The security changes made outside the form (FEAT-COMMODITIES 4), one command each. */
export function useSecurityActions() {
  const client = useClient()
  const queryClient = useQueryClient()
  const router = useRouter()
  const route = useRoute()
  const toast = useToast()
  const undo = useUndoRedo()
  const { t } = useI18n()

  const removeM = useKuduCashMutation({
    mutationFn: (v: { id: string; prices: number }) => client.call('delete_commodity', v),
  })

  return {
    /** §4.4: deletes the security and the `prices` agreed to, then "Deleted {name}" with Undo. */
    async remove(security: CommodityDto, prices: number): Promise<void> {
      await removeM.mutateAsync({ id: security.id, prices })
      // Leave its page before the refresh, so that the page never asks for what is gone.
      if (route.params.commodityId === security.id) await router.push('/securities')
      await queryClient.invalidateQueries()
      toast.show({
        text: t('securities.toast.deleted', { name: security.name }),
        action: { label: t('command.history.undo'), run: () => void undo.undo() },
      })
    },
  }
}

export type SecurityActions = ReturnType<typeof useSecurityActions>
