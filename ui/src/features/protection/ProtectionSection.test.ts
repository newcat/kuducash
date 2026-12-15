import { cleanup, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { resetToasts } from '@/design-system/components/toast'
import { settle, stubLayout } from '@/test/shell'
import { mountProtection } from './testing'

describe('Settings → Book → Protection', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    resetToasts()
    restore()
  })

  it('FEAT-BOOK-ENCRYPTION 1: a protected book on desktop shows its actions and the Remember switch', async () => {
    await mountProtection()
    expect(screen.getByRole('heading', { name: 'Protection' })).toBeTruthy()
    expect(screen.getByText('Protected with a passphrase.')).toBeTruthy()
    for (const name of ['Change passphrase…', 'Show recovery key…', 'Remove protection…'])
      expect(screen.getByRole('button', { name })).toBeTruthy()
    expect(
      screen.getByText(
        'This computer opens the book without asking for the passphrase. Anyone who can use your user account here can open it.',
      ),
    ).toBeTruthy()
  })

  it('FEAT-BOOK-ENCRYPTION-AC15: the Remember switch calls remember_device on and off', async () => {
    const { client } = await mountProtection()
    const toggle = screen.getByRole('switch', { name: 'Remember on this device' })
    expect(toggle.getAttribute('aria-checked')).toBe('false')
    await userEvent.click(toggle)
    await settle()
    expect(client.calls.filter((c) => c.name === 'remember_device').map((c) => c.request)).toEqual([
      { on: true },
    ])
    expect(toggle.getAttribute('aria-checked')).toBe('true')
    await userEvent.click(toggle)
    await settle()
    expect(client.calls.filter((c) => c.name === 'remember_device').at(-1)?.request).toEqual({
      on: false,
    })
    expect(toggle.getAttribute('aria-checked')).toBe('false')
    // Not a book change: nothing for undo.
    expect(client.calls.some((c) => c.name.startsWith('history'))).toBe(false)
  })

  it('NFR-SECURITY 8.3: without a keychain the switch is disabled with the explanation', async () => {
    await mountProtection({
      handlers: { device_status: () => ({ remembered: false, keychain_available: false }) },
    })
    expect(
      screen.getByRole('switch', { name: 'Remember on this device' }).hasAttribute('disabled'),
    ).toBe(true)
    expect(
      screen.getByText('Your system has no password storage that KuduCash can use.'),
    ).toBeTruthy()
  })

  it('FEAT-BOOK-ENCRYPTION-AC13: web: neither Protect nor Remove in Settings, and no Remember switch', async () => {
    await mountProtection({ mode: 'web' })
    expect(screen.getByRole('button', { name: 'Change passphrase…' })).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Show recovery key…' })).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Remove protection…' })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Protect with a passphrase…' })).toBeNull()
    expect(screen.queryByRole('switch', { name: 'Remember on this device' })).toBeNull()
  })
})
