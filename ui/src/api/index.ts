import { inject, type InjectionKey } from 'vue'
import type { OcashClient } from './client'
import { createHttpClient } from './http'
import { createTauriClient } from './tauri'

export type { OcashClient } from './client'

/** Whether the page runs inside the Tauri desktop shell. */
export function isDesktop(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

export const clientKey: InjectionKey<OcashClient> = Symbol('ocash-client')

export function createClient(onConnection?: (up: boolean) => void): OcashClient {
  return isDesktop() ? createTauriClient() : createHttpClient(undefined, onConnection)
}

export function useClient(): OcashClient {
  const client = inject(clientKey)
  if (!client) throw new Error('no OcashClient provided')
  return client
}
