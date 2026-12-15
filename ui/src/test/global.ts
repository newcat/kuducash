import { ref } from 'vue'
import { createKuduCashI18n, type UiLanguage } from '@/i18n'
import { formatKey, type FormatContext } from '@/i18n/context'
import { createFakePlatform } from '@/platform/fake'
import { platformKey, type Platform } from '@/platform/platform'

export const TEST_FORMAT: FormatContext = {
  language: 'en',
  formats: 'en-US',
  dateFormat: 'region',
  firstDay: 'region',
  defaultCurrency: 'EUR',
}

/** Mount options for component tests: i18n, a fake platform and a fixed format context. */
export function testGlobal(
  opts: {
    language?: UiLanguage
    platform?: Partial<Platform>
    format?: Partial<FormatContext>
  } = {},
) {
  const format: FormatContext = { ...TEST_FORMAT, ...opts.format }
  return {
    plugins: [createKuduCashI18n(opts.language ?? format.language)],
    provide: {
      [platformKey as symbol]: createFakePlatform(opts.platform),
      [formatKey as symbol]: ref(format),
    },
  }
}
