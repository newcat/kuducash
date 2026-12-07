/**
 * The unlock screen's status message (FEAT-UNLOCK 2.3): why the book is locked. One reason
 * is known at a time; the order below is the spec's priority.
 */
export type Translate = (key: string, params?: Record<string, string>, plural?: number) => string

export function statusMessage(
  reason: string | null,
  ctx: { idleMinutes: number; maxHours: number },
  t: Translate,
): string | null {
  switch (reason) {
    case 'drafts_discarded':
      return t('unlock.status.drafts_discarded')
    case 'idle':
    case 'session.idle':
      return t('unlock.status.idle', { n: String(ctx.idleMinutes) }, ctx.idleMinutes)
    case 'session.unknown':
      return t('unlock.status.server_restarted')
    case 'session.max_age':
      return t('unlock.status.max_age', { n: String(ctx.maxHours) }, ctx.maxHours)
    case 'session.locked_elsewhere':
      return t('unlock.status.locked_elsewhere')
    case 'remembered_failed':
      return t('unlock.status.remembered_failed')
    default:
      return null
  }
}
