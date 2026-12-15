import { inject, type InjectionKey } from 'vue'
import type { KuduCashClient } from './client'
import { createHttpClient } from './http'
import { createTauriClient } from './tauri'

export type { KuduCashClient } from './client'

/** Whether the page runs inside the Tauri desktop shell. */
export function isDesktop(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

export const clientKey: InjectionKey<KuduCashClient> = Symbol('kuducash-client')

export function createClient(onConnection?: (up: boolean) => void): KuduCashClient {
  return isDesktop() ? createTauriClient() : createHttpClient(undefined, onConnection)
}

export function useClient(): KuduCashClient {
  const client = inject(clientKey)
  if (!client) throw new Error('no KuduCashClient provided')
  return client
}
