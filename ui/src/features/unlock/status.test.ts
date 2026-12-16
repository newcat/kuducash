// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { createKuduCashI18n } from '@/i18n'
import { statusMessage } from './status'

const i18n = createKuduCashI18n('en')
const t = (key: string, params: Record<string, string> = {}, plural?: number) =>
  plural === undefined ? i18n.global.t(key, params) : i18n.global.t(key, params, plural)
const ctx = { idleMinutes: 15, maxHours: 12 }

describe('unlock status messages', () => {
  it('FEAT-UNLOCK-AC10: discarded drafts and idle locks', () => {
    expect(statusMessage('drafts_discarded', ctx, t)).toBe(
      'Unfinished transactions were discarded when the book locked.',
    )
    expect(statusMessage('idle', ctx, t)).toBe('Locked after 15 minutes without activity.')
    expect(statusMessage('session.idle', { ...ctx, idleMinutes: 1 }, t)).toBe(
      'Locked after 1 minute without activity.',
    )
  })

  it('FEAT-UNLOCK-AC14, AC17 and the other reasons', () => {
    expect(statusMessage('session.unknown', ctx, t)).toBe(
      'The KuduCash server restarted, so your book was locked.',
    )
    expect(statusMessage('session.max_age', ctx, t)).toBe('Your session ended after 12 hours.')
    expect(statusMessage('session.locked_elsewhere', ctx, t)).toBe(
      'Locked on another device or tab.',
    )
    expect(statusMessage('remembered_failed', ctx, t)).toBe(
      'The saved passphrase on this device no longer works. Enter the current passphrase.',
    )
    expect(statusMessage('session.locked', ctx, t)).toBeNull()
    expect(statusMessage(null, ctx, t)).toBeNull()
  })
})
