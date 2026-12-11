import type { SearchTermDto } from '@/api/generated/types'
import { parseNumber } from '@/i18n/parse/number'
import { separatorsFor } from '@/i18n/parse/separators'

/** Every quote that opens or closes a phrase (FEAT-SEARCH 3.1): straight and typographic. */
const QUOTES = new Set(['"', '„', '“', '”', '«', '»'])
const MINUS = new Set(['-', '−'])

/**
 * Splits a search text into terms (FEAT-SEARCH 3.1). The one tokenizer of the search, the palette
 * and the register filter. Text between quotes is one phrase (an unclosed quote runs to the end;
 * blank phrases are dropped); the rest splits at whitespace into words. A word that reads as a
 * number in the locale of `formats` carries its `amount` as a decimal string; a leading minus is
 * ignored for that, as amounts are compared without sign. Matching is the core's.
 */
export function searchTerms(text: string, formats: string): SearchTermDto[] {
  const seps = separatorsFor(formats)
  const terms: SearchTermDto[] = []
  let current = ''
  let inPhrase = false
  const endWord = () => {
    if (current !== '') terms.push(word(current, seps))
    current = ''
  }
  const endPhrase = () => {
    if (current.trim() !== '') terms.push({ kind: 'phrase', text: current, amount: null })
    current = ''
  }
  for (const ch of text) {
    if (QUOTES.has(ch)) {
      if (inPhrase) endPhrase()
      else endWord()
      inPhrase = !inPhrase
    } else if (!inPhrase && /\s/u.test(ch)) {
      endWord()
    } else {
      current += ch
    }
  }
  if (inPhrase) endPhrase()
  else endWord()
  return terms
}

function word(text: string, seps: ReturnType<typeof separatorsFor>): SearchTermDto {
  const first = text[0]
  const unsigned = first !== undefined && MINUS.has(first) ? text.slice(1) : text
  const n = parseNumber(unsigned, seps)
  return { kind: 'word', text, amount: n.ok ? n.digits : null }
}
