import { describe, expect, it } from 'vitest'
import { createKuduCashI18n, setLanguage } from './index'
import { resolveFormats, resolveLanguage } from './locale'

describe('locale resolution', () => {
  it('NFR-I18N-AC12: de-AT system → German UI and de-AT formats', () => {
    expect(resolveLanguage('system', ['de-AT'])).toBe('de')
    expect(resolveFormats('system', ['de-AT'])).toBe('de-AT')
  })

  it('NFR-I18N-AC12: fr-FR system → English UI', () => {
    expect(resolveLanguage('system', ['fr-FR'])).toBe('en')
  })

  it('NFR-I18N-AC12: browser [fr-FR, de-DE] → German UI, fr-FR formats', () => {
    expect(resolveLanguage('system', ['fr-FR', 'de-DE'])).toBe('de')
    expect(resolveFormats('system', ['fr-FR', 'de-DE'])).toBe('fr-FR')
  })

  it('explicit preferences win; unsupported formats fall back to en-US', () => {
    expect(resolveLanguage('en', ['de-DE'])).toBe('en')
    expect(resolveFormats('de-CH', ['en-US'])).toBe('de-CH')
    expect(resolveFormats('system', [])).toBe('en-US')
    expect(resolveFormats('system', ['not a locale!'])).toBe('en-US')
  })

  it('NFR-I18N-AC17: setLanguage changes the lang attribute from en to de', () => {
    const i18n = createKuduCashI18n('en')
    setLanguage(i18n, 'en')
    expect(document.documentElement.lang).toBe('en')
    setLanguage(i18n, 'de')
    expect(document.documentElement.lang).toBe('de')
    expect(i18n.global.t('error.app.nothing_to_undo')).toBe('Es gibt nichts rückgängig zu machen.')
  })
})
