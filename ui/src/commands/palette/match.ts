/** Palette matching (UX-APP-SHELL 6.5): case- and accent-insensitive, prefixes and initials first. */

/** NFD, without combining marks, lower case (NFR-I18N 8.3). */
export function normalise(s: string): string {
  return s.normalize('NFD').replace(/\p{M}/gu, '').toLocaleLowerCase()
}

export interface Candidate {
  id: string
  label: string
  /** The location, such as an account's full path; matches score below the label. */
  path?: string
  synonyms?: readonly string[]
}

const words = (s: string) => s.split(/[^\p{L}\p{N}]+/u).filter(Boolean)

/** Whether the query is made of prefixes of successive words: "ccard" in "credit card". */
function initials(q: string, ws: readonly string[], qi = 0, wi = 0): boolean {
  if (qi === q.length) return true
  for (let w = wi; w < ws.length; w++) {
    const word = ws[w] as string
    for (let k = Math.min(word.length, q.length - qi); k >= 1; k--) {
      if (word.startsWith(q.slice(qi, qi + k)) && initials(q, ws, qi + k, w + 1)) return true
    }
  }
  return false
}

function scoreText(q: string, text: string): number {
  const n = normalise(text)
  if (n === q) return 1000
  if (n.startsWith(q)) return 800
  const ws = words(n)
  if (ws.some((w) => w.startsWith(q))) return 600
  if (initials(q.replace(/\s+/g, ''), ws)) return 400
  if (n.includes(q)) return 200
  return 0
}

/** 0 = no match; exact 1000 > prefix 800 > word prefix 600 > initials 400 > substring 200. */
export function score(query: string, c: Candidate): number {
  const q = normalise(query).trim()
  if (q === '') return 0
  let best = scoreText(q, c.label)
  for (const s of c.synonyms ?? []) best = Math.max(best, scoreText(q, s) - 50)
  if (c.path) best = Math.max(best, scoreText(q, c.path) - 100)
  return Math.max(best, 0)
}

/** The matching items, best first; equal scores keep their order. */
export function rank<C extends Candidate>(query: string, items: readonly C[], limit = 50): C[] {
  return items
    .map((item, index) => ({ item, index, s: score(query, item) }))
    .filter((x) => x.s > 0)
    .sort((a, b) => b.s - a.s || a.index - b.index)
    .slice(0, limit)
    .map((x) => x.item)
}
