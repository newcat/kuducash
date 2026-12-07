import { cleanup, screen } from '@testing-library/vue'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { useCommandRegistry } from '@/commands/registry'
import { resetToasts, useToast } from '@/design-system/components/toast'
import { settle, stubLayout } from '@/test/shell'
import { mountProtection } from './testing'

const available = () =>
  useCommandRegistry()
    .inContext(null)
    .filter((c) => c.id.startsWith('book.') && c.available())
    .map((c) => c.id)

describe('protection commands', () => {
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

  it('FEAT-BOOK-ENCRYPTION 10: commands follow the book state on desktop', async () => {
    const { shell } = await mountProtection()
    expect(available()).toEqual(
      expect.arrayContaining([
        'book.changePassphrase',
        'book.showRecoveryKey',
        'book.removeProtection',
        'book.rememberOnDevice',
      ]),
    )
    expect(available()).not.toContain('book.protect')
    shell.opened({
      ...(shell.state.kind === 'open' ? shell.state.book : ({} as never)),
      encrypted: false,
    })
    await settle()
    expect(available()).toContain('book.protect')
    expect(available()).not.toContain('book.changePassphrase')
    expect(available()).not.toContain('book.rememberOnDevice')
  })

  it('FEAT-BOOK-ENCRYPTION-AC13: web: neither Protect nor Remove is available in the palette', async () => {
    const { shell } = await mountProtection({ mode: 'web' })
    expect(available()).not.toContain('book.removeProtection')
    expect(available()).not.toContain('book.rememberOnDevice')
    shell.opened({
      ...(shell.state.kind === 'open' ? shell.state.book : ({} as never)),
      encrypted: false,
    })
    await settle()
    expect(available()).not.toContain('book.protect')
  })

  it('book.rememberOnDevice flips its label and the device state', async () => {
    const { client } = await mountProtection()
    const command = useCommandRegistry().byId('book.rememberOnDevice')!
    expect(command.label).toBe('command.book.remember_on_device')
    await command.run()
    await settle()
    expect(client.calls.find((c) => c.name === 'remember_device')?.request).toEqual({ on: true })
    expect(command.label).toBe('command.book.forget_on_device')
    expect(useToast().toasts.value.map((t) => t.text)).toContain(
      'This book is now remembered on this device.',
    )
  })

  it('book.changePassphrase opens Settings → Book with its dialog', async () => {
    const { router } = await mountProtection()
    await router.push('/overview')
    await settle()
    await useCommandRegistry().byId('book.changePassphrase')!.run()
    await settle()
    expect(router.currentRoute.value.path).toBe('/settings/book')
    expect(screen.getByRole('dialog', { name: 'Change passphrase' })).toBeTruthy()
  })
})
