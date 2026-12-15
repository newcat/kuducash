import type { OpenResultDto, UnlockResultDto } from '@/api/generated/types'

type Translate = (key: string, params?: Record<string, string>) => string

/** An outcome of opening or unlocking that's shown inline with a next step (UX-APP-SHELL 1.1). */
export type BookProblem = Extract<
  OpenResultDto | UnlockResultDto,
  {
    kind:
      | 'not_found'
      | 'not_a_kuducash_book'
      | 'in_use'
      | 'too_new'
      | 'damaged'
      | 'unencrypted'
      | 'wrong_key'
  }
>

export function isBookProblem(r: OpenResultDto | UnlockResultDto): r is BookProblem {
  return [
    'not_found',
    'not_a_kuducash_book',
    'in_use',
    'too_new',
    'damaged',
    'unencrypted',
    'wrong_key',
  ].includes(r.kind)
}

/** The message for a problem; `recovery` picks the recovery-key wording for a wrong key. */
export function problemMessage(p: BookProblem, t: Translate, recovery = false): string {
  switch (p.kind) {
    case 'wrong_key':
      return t(recovery ? 'unlock.wrong_recovery_key' : 'unlock.wrong_passphrase')
    case 'too_new':
      return t('book.problem.too_new', { version: String(p.format_version) })
    case 'damaged':
      return p.latest_backup
        ? t('book.problem.damaged_backup', { backup: p.latest_backup })
        : t('book.problem.damaged')
    default:
      return t(`book.problem.${p.kind}`)
  }
}
