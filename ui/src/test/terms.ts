import { expect } from 'vitest'
import terms from '@/i18n/terms/en.json'

/** Keys whose message is spec copy using a forbidden word in another sense (the verb "Split"). */
export const ALLOWED_KEYS: readonly string[] = terms.allowedKeys

/** UX-PRINCIPLES-AC5: no plain-mode English text contains a forbidden term. */
export function expectNoForbiddenTerm(text: string): void {
  let t = text.toLowerCase()
  for (const phrase of terms.allowed) t = t.replaceAll(phrase.toLowerCase(), '')
  for (const term of terms.forbidden) expect(t, term).not.toContain(term)
}
