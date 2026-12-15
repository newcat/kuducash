import { isDesktop } from '@/api'
import type { KuduCashClient } from '@/api/client'
import { createDesktopPlatform } from './desktop'
import type { Platform } from './platform'
import { createWebPlatform } from './web'

export { platformKey, usePlatform, type Platform } from './platform'

export function createPlatform(client: KuduCashClient, t: (key: string) => string): Platform {
  return isDesktop() ? createDesktopPlatform(client, t) : createWebPlatform()
}
