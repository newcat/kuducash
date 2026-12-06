import { createOcashI18n, type UiLanguage } from '@/i18n'
import { createFakePlatform } from '@/platform/fake'
import { platformKey, type Platform } from '@/platform/platform'

/** Mount options for component tests: i18n and a fake platform. */
export function testGlobal(opts: { language?: UiLanguage; platform?: Partial<Platform> } = {}) {
  return {
    plugins: [createOcashI18n(opts.language ?? 'en')],
    provide: { [platformKey as symbol]: createFakePlatform(opts.platform) },
  }
}
