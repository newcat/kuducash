import type { Separators } from './separators'
import { SPACES } from './separators'

/** A number typed in one operand: unsigned, ASCII digits, '.' as the decimal point. */
export type NumberToken = { ok: true; digits: string } | { ok: false }

const ASCII = '0123456789'

function toAscii(text: string, seps: Separators): string {
  let out = ''
  for (const ch of text) {
    const native = seps.digits.indexOf(ch)
    out += native >= 0 && !ASCII.includes(ch) ? String(native) : ch
  }
  return out
}

/** Integer digits with group separators only between groups of the right size (4.4). */
function ungroup(int: string, groups: readonly string[], primary: number, secondary: number) {
  let segments = [int]
  for (const g of groups) segments = segments.flatMap((s) => s.split(g))
  if (!segments.every((s) => /^\d*$/.test(s))) return null
  if (segments.length === 1) return segments[0] ?? ''
  const last = segments.at(-1) ?? ''
  const first = segments[0] ?? ''
  const middle = segments.slice(1, -1)
  if (last.length !== primary) return null
  if (middle.some((s) => s.length !== secondary)) return null
  if (first.length < 1 || first.length > secondary) return null
  return segments.join('')
}

interface Convention {
  decimal: string
  groups: readonly string[]
  primary: number
  secondary: number
  /** The other separator, accepted as the decimal point under rule 4.3. */
  other: string | null
}

function parseWith(text: string, c: Convention): NumberToken {
  const decimals = text.split(c.decimal).length - 1
  let int = text
  let frac = ''
  if (decimals > 1) return { ok: false }
  if (decimals === 1) {
    ;[int = '', frac = ''] = text.split(c.decimal)
  } else if (c.other !== null && text.split(c.other).length === 2) {
    // 4.3: the other separator once, not followed by exactly three digits, is the decimal point.
    const [before = '', after = ''] = text.split(c.other)
    if (!/^\d{3}$/.test(after)) {
      int = before
      frac = after
    }
  }
  if (!/^\d*$/.test(frac)) return { ok: false }
  const digits = ungroup(int, c.groups, c.primary, c.secondary)
  if (digits === null || (digits === '' && frac === '')) return { ok: false }
  return { ok: true, digits: frac === '' ? digits || '0' : `${digits || '0'}.${frac}` }
}

/** Parses one unsigned operand by NFR-I18N 4.3–4.5. */
export function parseNumber(raw: string, seps: Separators): NumberToken {
  const spaceGroups = SPACES.includes(seps.group)
  let text = toAscii(raw, seps)
  if (!spaceGroups) for (const s of SPACES) text = text.split(s).join('')
  else text = text.trim()
  const other = seps.decimal === ',' ? '.' : seps.decimal === '.' ? ',' : null
  // In de-DE the other separator '.' is also the group separator: rule 4.3 applies to it.
  const result = parseWith(text, {
    decimal: seps.decimal,
    groups: seps.groupAlt,
    primary: seps.primary,
    secondary: seps.secondary,
    other,
  })
  if (result.ok || other === null) return result
  // A value copied in the other convention, with both separators (Review Focus 1):
  // `1,234.50` in de-DE. Only an unambiguous reading is accepted.
  if (text.includes('.') && text.includes(',')) {
    return parseWith(text, {
      decimal: other,
      groups: [seps.decimal],
      primary: 3,
      secondary: 3,
      other: null,
    })
  }
  return result
}
