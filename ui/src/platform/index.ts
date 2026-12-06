import { isDesktop } from '@/api'
import { createDesktopPlatform } from './desktop'
import type { Platform } from './platform'
import { createWebPlatform } from './web'

export { platformKey, usePlatform, type Platform } from './platform'

export function createPlatform(): Platform {
  return isDesktop() ? createDesktopPlatform() : createWebPlatform()
}
