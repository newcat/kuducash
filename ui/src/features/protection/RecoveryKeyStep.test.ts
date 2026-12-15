import { cleanup, render, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { useToast } from '@/design-system/components/toast'
import type { Platform } from '@/platform/platform'
import { testGlobal } from '@/test/global'
import { settle } from '@/test/shell'
import RecoveryKeyPrintout from './RecoveryKeyPrintout.vue'
import RecoveryKeyStep from './RecoveryKeyStep.vue'

const KEY = '0C51-260Z-4RPK-8ET2-9585-EQK5-DHSQ-N0C8-HYB9-V95B-PAWW-1HYE-TQE0-NDFR'

function setup(platform: Partial<Platform> = {}) {
  return render(RecoveryKeyStep, {
    props: { recoveryKey: KEY, bookName: 'Haushalt' },
    global: testGlobal({ platform }),
  })
}

describe('RecoveryKeyStep', () => {
  afterEach(() => {
    cleanup()
    for (const t of useToast().toasts.value) useToast().dismiss(t.id)
  })

  it('FEAT-BOOK-ENCRYPTION-AC5: Continue disabled until the checkbox; Skip shows Skip anyway and Back', async () => {
    const view = setup()
    expect(screen.getByRole('heading', { name: 'Save your recovery key' })).toBeTruthy()
    const cont = screen.getByRole('button', { name: 'Continue' })
    expect(cont.hasAttribute('disabled')).toBe(true)
    await userEvent.click(screen.getByRole('checkbox', { name: "I've saved my recovery key" }))
    expect(cont.hasAttribute('disabled')).toBe(false)
    await userEvent.click(cont)
    expect(view.emitted('done')).toHaveLength(1)
    await userEvent.click(screen.getByRole('button', { name: 'Skip for now' }))
    expect(
      screen.getByText(
        'Without a recovery key, nobody can open this book if the passphrase is forgotten, not even you.',
      ),
    ).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Back' }))
    expect(screen.getByRole('button', { name: 'Continue' })).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Skip for now' }))
    await userEvent.click(screen.getByRole('button', { name: 'Skip anyway' }))
    expect(view.emitted('skipped')).toHaveLength(1)
  })

  it('shows the key in two lines of seven groups, spelled for screen readers', () => {
    setup()
    const lines = document.querySelectorAll('.recovery-step__line')
    expect([...lines].map((l) => l.textContent)).toEqual([
      '0C51-260Z-4RPK-8ET2-9585-EQK5-DHSQ-',
      'N0C8-HYB9-V95B-PAWW-1HYE-TQE0-NDFR',
    ])
    expect(screen.getByText(/^Recovery key: 0 C 5 1, 2 6 0 Z/)).toBeTruthy()
  })

  it('Copy says whether KuduCash clears the clipboard', async () => {
    const copySecret = vi.fn(() => Promise.resolve('clears' as const))
    setup({ copySecret })
    await userEvent.click(screen.getByRole('button', { name: 'Copy' }))
    await settle()
    expect(copySecret).toHaveBeenCalledWith(KEY)
    expect(useToast().toasts.value.at(-1)?.text).toBe(
      'Copied. KuduCash clears the clipboard in 60 seconds.',
    )
    cleanup()
    setup({ copySecret: () => Promise.resolve('manual' as const) })
    await userEvent.click(screen.getByRole('button', { name: 'Copy' }))
    await settle()
    expect(useToast().toasts.value.at(-1)?.text).toBe('Remember to clear your clipboard.')
  })

  it('Print and Save as file use the platform; the file holds the printout text', async () => {
    const print = vi.fn()
    const saveTextFile = vi.fn(() => Promise.resolve(true))
    setup({ print, saveTextFile })
    await userEvent.click(screen.getByRole('button', { name: 'Print…' }))
    expect(print).toHaveBeenCalledOnce()
    await userEvent.click(screen.getByRole('button', { name: 'Save as file…' }))
    const [name, contents] = saveTextFile.mock.calls[0] as unknown as [string, string]
    expect(name).toBe('KuduCash recovery key - Haushalt.txt')
    expect(contents).toContain(KEY)
    expect(contents).toContain('Haushalt')
  })

  it('FEAT-BOOK-ENCRYPTION-AC6: the printout holds book name, date, key and instructions only', () => {
    render(RecoveryKeyPrintout, {
      props: { recoveryKey: KEY, bookName: 'Haushalt', date: '2026-12-05' },
      global: testGlobal(),
    })
    const text = document.querySelector('.recovery-printout')?.textContent ?? ''
    expect(text).toContain('KuduCash')
    expect(text).toContain('Recovery key for Haushalt')
    expect(text).toContain('December 5, 2026')
    expect(text).toContain(KEY)
    expect(text).toContain('Use recovery key instead')
    expect(text).not.toMatch(/[€$]|\d+\.\d{2}/)
  })
})
