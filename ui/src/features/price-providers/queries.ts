import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { toValue, type MaybeRefOrGetter } from 'vue'
import { useClient } from '@/api'
import type { KuduCashError } from '@/api/errors'
import type { PriceProviderDto, PriceProviderRowDto, ProviderDraftDto } from '@/api/generated/types'
import { useKuduCashMutation } from '@/api/queries'

/** Query keys of the price providers views (FEAT-PRICE-PROVIDERS). */
export const providerKeys = {
  list: ['list_price_providers'] as const,
  one: (id: string) => ['get_price_provider', id] as const,
}

/** The providers, in order of name (FEAT-PRICE-PROVIDERS 2.2). */
export function useProviders() {
  const client = useClient()
  return useQuery<PriceProviderRowDto[], KuduCashError>({
    queryKey: providerKeys.list,
    queryFn: () => client.call('list_price_providers', {}),
    retry: false,
  })
}

/** One provider as saved; `null` or an empty id waits. */
export function useProvider(id: MaybeRefOrGetter<string | null>) {
  const client = useClient()
  return useQuery<PriceProviderDto, KuduCashError>({
    queryKey: () => providerKeys.one(toValue(id) ?? ''),
    queryFn: () => client.call('get_price_provider', { id: toValue(id) ?? '' }),
    enabled: () => toValue(id) !== null,
    retry: false,
  })
}

/**
 * Create, update, delete and approve. Each refreshes the list; a saved provider also
 * refreshes its own copy. Deleting changes the price settings of every commodity that named
 * the provider, so it refreshes all queries.
 */
export function useProviderMutations() {
  const client = useClient()
  const queryClient = useQueryClient()
  const refresh = async (id?: string) => {
    await queryClient.invalidateQueries({ queryKey: providerKeys.list })
    if (id !== undefined) await queryClient.invalidateQueries({ queryKey: providerKeys.one(id) })
  }
  const create = useKuduCashMutation({
    mutationFn: (draft: ProviderDraftDto) => client.call('create_price_provider', draft),
  })
  const update = useKuduCashMutation({
    mutationFn: (v: { id: string; draft: ProviderDraftDto }) =>
      client.call('update_price_provider', v),
  })
  const remove = useKuduCashMutation({
    mutationFn: (id: string) => client.call('delete_price_provider', { id }),
  })
  const approve = useKuduCashMutation({
    mutationFn: (id: string) => client.call('approve_price_provider', { id }),
  })
  return {
    create: async (draft: ProviderDraftDto) => {
      const saved = await create.mutateAsync(draft)
      await refresh(saved.id)
      return saved
    },
    update: async (id: string, draft: ProviderDraftDto) => {
      const saved = await update.mutateAsync({ id, draft })
      await refresh(id)
      return saved
    },
    remove: async (id: string) => {
      await remove.mutateAsync(id)
      await queryClient.invalidateQueries()
    },
    approve: async (id: string) => {
      const saved = await approve.mutateAsync(id)
      await refresh(id)
      return saved
    },
    pending: () => create.isPending.value || update.isPending.value,
    removing: () => remove.isPending.value,
    approving: () => approve.isPending.value,
  }
}
