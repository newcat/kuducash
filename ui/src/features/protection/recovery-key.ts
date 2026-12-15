/**
 * The recovery key as typed (NFR-SECURITY 2): Crockford base32, 52 key characters and a
 * 4-character checksum (the first 20 bits of SHA-256 over the 32-byte key), shown as 14
 * groups of 4. It mirrors the core's codec, so a typo shows before anything is sent.
 */
const ALPHABET = '0123456789ABCDEFGHJKMNPQRSTVWXYZ'
const DATA_CHARS = 52
const TOTAL_CHARS = 56
const GROUP = 4

/** Upper case with Crockford's substitutions; separators are dropped by the caller. */
function normalise(c: string): string {
  const u = c.toUpperCase()
  return u === 'I' || u === 'L' ? '1' : u === 'O' ? '0' : u
}

const isSeparator = (c: string) => c === '-' || /\s/.test(c)

/** The typed characters without separators, normalised. */
function characters(text: string): string[] {
  // eslint-disable-next-line @typescript-eslint/no-misused-spread -- code points are what's typed; a key is ASCII
  return [...text].filter((c) => !isSeparator(c)).map(normalise)
}

/**
 * Formats typed or pasted input into groups of 4 and keeps the caret after the same
 * character it followed (FEAT-UNLOCK 3.1).
 */
export function formatRecoveryKeyInput(
  raw: string,
  caret: number,
): { text: string; caret: number } {
  const chars = characters(raw)
  const before = characters(raw.slice(0, caret)).length
  let text = ''
  chars.forEach((c, i) => {
    if (i > 0 && i % GROUP === 0) text += '-'
    text += c
  })
  return { text, caret: Math.min(before + Math.floor(before / GROUP), text.length) }
}

export interface RecoveryKeyCheck {
  /** All 56 characters are there. */
  complete: boolean
  /** Complete, decodable and with a matching checksum. */
  valid: boolean
  /** The first group (1-based) with a character a key can't contain, if any. */
  typoGroup: number | null
}

/** Checks typed text the way the core will, before anything is sent (NFR-SECURITY 2.2). */
export async function checkRecoveryKey(text: string): Promise<RecoveryKeyCheck> {
  const chars = characters(text)
  const values = chars.map((c) => ALPHABET.indexOf(c))
  const bad = values.findIndex((v) => v < 0)
  const typoGroup = bad >= 0 ? Math.floor(bad / GROUP) + 1 : null
  const complete = chars.length === TOTAL_CHARS
  if (!complete || typoGroup !== null) return { complete, valid: false, typoGroup }
  const key = new Uint8Array(32)
  for (let i = 0; i < DATA_CHARS; i++) {
    for (let j = 0; j < 5; j++) {
      const bit = i * 5 + j
      const set = ((values[i] ?? 0) & (0x10 >> j)) !== 0
      if (bit >= 256) {
        // The padding bits must be zero.
        if (set) return { complete, valid: false, typoGroup: null }
      } else if (set) {
        key[bit >> 3] = (key[bit >> 3] ?? 0) | (0x80 >> (bit % 8))
      }
    }
  }
  const typed = values.slice(DATA_CHARS).reduce((acc, v) => acc * 32 + v, 0)
  const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', key))
  key.fill(0)
  const check = (digest[0] ?? 0) * 4096 + (digest[1] ?? 0) * 16 + ((digest[2] ?? 0) >> 4)
  return { complete, valid: typed === check, typoGroup: null }
}

/** "7 Q 2 M, K 9 X D, …": screen readers read the key group by group, spelled. */
export function spellRecoveryKey(key: string): string {
  return (
    key
      .split('-')
      // eslint-disable-next-line @typescript-eslint/no-misused-spread -- the key is ASCII
      .map((g) => [...g].join(' '))
      .join(', ')
  )
}

/** Today's calendar date on this device, for the printout. */
export function todayText(now = new Date()): string {
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${String(now.getFullYear())}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`
}

/**
 * The printout's text (FEAT-BOOK-ENCRYPTION 4.2): KuduCash, the book name, the date, the key and
 * three instructions, and nothing else from the book (AC6). The saved file holds the same.
 */
export function printoutLines(
  t: (key: string, params?: Record<string, string>) => string,
  bookName: string,
  formattedDate: string,
  recoveryKey: string,
): { title: string; date: string; key: string; instructions: string[] } {
  return {
    title: t('protection.printout.title', { book: bookName }),
    date: t('protection.printout.date', { date: formattedDate }),
    key: recoveryKey,
    instructions: [
      t('protection.printout.what'),
      t('protection.printout.how'),
      t('protection.printout.safe'),
    ],
  }
}

export function printoutText(lines: ReturnType<typeof printoutLines>): string {
  return ['KuduCash', lines.title, lines.date, '', lines.key, '', ...lines.instructions, ''].join(
    '\n',
  )
}
