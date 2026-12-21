import { afterEach, describe, expect, it, vi } from 'vitest'
import type { KuduCashClient } from '@/api/client'
import { createDesktopPlatform } from './desktop'
import { createWebPlatform } from './web'

afterEach(() => vi.unstubAllGlobals())

function stubClipboard() {
  const writeText = vi.fn(() => Promise.resolve())
  vi.stubGlobal('navigator', {
    userAgent: '',
    language: 'en',
    languages: ['en'],
    clipboard: { writeText },
  })
  return writeText
}

describe('copyText', () => {
  it('FEAT-PRICE-PROVIDERS-AC20: the web writes the text to the clipboard as it is', async () => {
    const writeText = stubClipboard()
    await createWebPlatform().copyText('# Guide\n')
    expect(writeText).toHaveBeenCalledWith('# Guide\n')
  })

  it('FEAT-PRICE-PROVIDERS-AC20: the desktop writes the text to the clipboard, not through copy_secret', async () => {
    const writeText = stubClipboard()
    const call = vi.fn()
    const client = { call } as unknown as KuduCashClient
    await createDesktopPlatform(client, (k) => k).copyText('# Guide\n')
    expect(writeText).toHaveBeenCalledWith('# Guide\n')
    expect(call).not.toHaveBeenCalled()
  })
})
