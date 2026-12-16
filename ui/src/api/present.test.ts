// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { createKuduCashI18n } from '@/i18n'
import keys from './generated/message-keys.json'
import { KuduCashError } from './errors'
import { presentError } from './present'

const i18n = createKuduCashI18n('en')
const t = (k: string, p?: Record<string, string>) => i18n.global.t(k, p ?? {})
const te = (k: string) => i18n.global.te(k, 'en')

describe('presenting errors', () => {
  it('UX-PRINCIPLES-AC12: an error message has no code, no stack and no raw database text', () => {
    for (const code of keys.errors) {
      const p = presentError(new KuduCashError(code, { retry_after_seconds: '30' }), t, te)
      expect(p.message, code).not.toContain(code)
      expect(p.message, code).not.toMatch(/\b[a-z_]+\.[a-z_]+\b/)
      expect(p.message, code).not.toMatch(/at \S+:\d+/)
      expect(p.message, code).not.toMatch(/SQLITE|panic/i)
      expect(p.details, code).toContain(code)
    }
  })

  it('UX-PRINCIPLES-AC12: every error message offers a next step', () => {
    // What happened, then what to do: two sentences, or one that is itself the instruction.
    // A few states need no action at all; they say so in one sentence.
    const nothingToDo = new Set([
      'app.nothing_to_undo',
      'app.nothing_to_redo',
      'transaction.already_voided',
      'transaction.not_voided',
    ])
    for (const code of keys.errors) {
      const p = presentError(new KuduCashError(code), t, te)
      const sentences = p.message.split(/(?<=[.:;])\s/).length
      const instruction = /^(Enter|Choose|Wait|Use|Open|Reload|Check)\b/.test(p.message)
      expect(sentences >= 2 || instruction || nothingToDo.has(code), code).toBe(true)
    }
  })

  it('an unknown code gives the generic message with the code in the details', () => {
    const p = presentError(new KuduCashError('nobody.knows'), t, te)
    expect(p.message).toBe(t('error.unknown'))
    expect(p.details).toContain('nobody.knows')
  })
})
