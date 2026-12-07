// Test helpers for the protection screens; imported by tests only.
import { screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { OcashError } from '@/api/errors'
import type { DeviceStatusDto, StrengthDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { BOOK, mountShell, openBookHandlers, settle } from '@/test/shell'
import { deviceStatus, openDialog } from './dialogs'

export const PASSPHRASE = 'glacier tulip mortar violin'
export const NEW_PASSPHRASE = 'harbor lantern pebble orchid'
export const KEY = '0C51-260Z-4RPK-8ET2-9585-EQK5-DHSQ-N0C8-HYB9-V95B-PAWW-1HYE-TQE0-NDFR'
const STRONG: StrengthDto = { score: 4, weak: false, warning: null, suggestions: [] }

/** Settings → Book with the book open; `encrypted` picks the book's state. */
export async function mountProtection(
  opts: { mode?: 'desktop' | 'web'; encrypted?: boolean; handlers?: MockHandlers } = {},
) {
  openDialog.value = null
  deviceStatus.value = null
  const mode = opts.mode ?? 'desktop'
  let status: DeviceStatusDto = { remembered: false, keychain_available: true }
  const m = await mountShell({
    mode,
    path: '/settings/book',
    handlers: openBookHandlers({
      device_status: () => status,
      remember_device: (r) => {
        status = { ...status, remembered: r.on }
        return {}
      },
      unprotected_backups: () => ({ count: 0 }),
      estimate_passphrase: () => STRONG,
      rewrite_progress: () => ({ phase: 'writing' }),
      cancel_rewrite: () => ({}),
      verify_key: (r) => {
        const ok =
          (r.current.kind === 'passphrase' && r.current.passphrase === PASSPHRASE) ||
          (r.current.kind === 'recovery_key' && r.current.recovery_key === KEY)
        if (!ok) throw new OcashError('app.wrong_key')
        return {}
      },
      protect_book: () => ({ recovery_key: KEY }),
      change_passphrase: () => ({ recovery_key: KEY }),
      remove_protection: () => ({ recovery_key: null }),
      show_recovery_key: (r) => {
        if (r.passphrase !== PASSPHRASE) throw new OcashError('app.wrong_key')
        return { recovery_key: KEY }
      },
      ...opts.handlers,
    }),
  })
  m.shell.opened({ ...BOOK, encrypted: opts.encrypted ?? true }, undefined)
  await settle()
  return m
}

export async function fillNewPassphrase(text = NEW_PASSPHRASE): Promise<void> {
  await userEvent.type(screen.getByLabelText('Passphrase'), text)
  await userEvent.type(screen.getByLabelText('Repeat passphrase'), text)
  await new Promise((resolve) => setTimeout(resolve, 200))
  await settle()
}

/** Ticks "I've saved my recovery key" and continues. */
export async function finishRecoveryStep(): Promise<void> {
  await userEvent.click(screen.getByRole('checkbox', { name: "I've saved my recovery key" }))
  await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
  await settle()
}
